//! Opt-in performance diagnostics, built only with `--features perf-diag`.
//! Bevy's frame time, entity count and process memory diagnostics are logged
//! every five seconds; with `--perf <new-dir>` every rendered frame is also
//! recorded (real frame time, entities, process memory, heap allocations,
//! mesh and image assets added or modified)
//! and written to `<dir>/frames.csv` when the app exits.
//! `tools/perf_report.py` turns the record into averages and percentiles.
//! Nothing here touches the simulation or the presentation.
use std::alloc::System;
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::diagnostic::{
    DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin,
    LogDiagnosticsPlugin, SystemInformationDiagnosticsPlugin,
};
use bevy::ecs::entity::Entities;
use bevy::prelude::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

/// Counts heap allocations so a frame's allocation burst can be recorded.
#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// Bevy's diagnostics plus the per-frame record when `dir` is set.
pub struct PerfPlugin {
    pub dir: Option<PathBuf>,
}

impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            FrameTimeDiagnosticsPlugin::default(),
            EntityCountDiagnosticsPlugin::default(),
            SystemInformationDiagnosticsPlugin,
            LogDiagnosticsPlugin {
                wait_duration: Duration::from_secs(5),
                ..default()
            },
        ));
        if visual::env::is_set("KH2RW_GPU_ALLOC_REPORT") {
            app.add_systems(Last, gpu_alloc_report);
        }
        if let Some(dir) = &self.dir {
            app.insert_resource(PerfRecord {
                dir: dir.clone(),
                started: Instant::now(),
                region: Region::new(GLOBAL),
                rows: Vec::with_capacity(1 << 16),
                written: false,
            })
            // Before the cap's sleep, so a row's `slept` is the sleep that
            // ended the previous frame, inside this row's `frame_ms`.
            .add_systems(
                Last,
                (record_frame, write_record)
                    .chain()
                    .before(visual::frame_limit::FrameLimitSet),
            );
        }
    }
}

struct Row {
    /// Since the plugin was built, at the end of the frame (ms).
    at_ms: f64,
    /// Real time since the previous frame (ms).
    frame_ms: f64,
    /// The part of `frame_ms` spent sleeping for the frame cap (ms).
    slept_ms: f64,
    /// Virtual time is paused (unattended runs warm up paused).
    paused: bool,
    /// Fixed-timestep ticks run this frame.
    fixed_ticks: u32,
    entities: u32,
    /// Process memory (GiB), as last sampled by the sysinfo task.
    process_gib: f64,
    allocations: usize,
    allocated_bytes: usize,
    /// Heap in use at the end of the frame.
    heap_bytes: i64,
    /// Mesh and image assets added and modified this frame (each one is
    /// uploaded to the GPU again).
    meshes_added: u32,
    meshes_modified: u32,
    images_added: u32,
    images_modified: u32,
}

/// Counts this frame's added and modified assets of one type.
fn count<A: Asset>(events: &mut MessageReader<AssetEvent<A>>) -> (u32, u32) {
    events.read().fold((0, 0), |(a, m), e| match e {
        AssetEvent::Added { .. } => (a + 1, m),
        AssetEvent::Modified { .. } => (a, m + 1),
        _ => (a, m),
    })
}

#[derive(Resource)]
struct PerfRecord {
    dir: PathBuf,
    started: Instant,
    region: Region<'static, System>,
    rows: Vec<Row>,
    written: bool,
}

// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
fn record_frame(
    virt: Res<Time<Virtual>>,
    fixed: Res<Time<Fixed>>,
    entities: &Entities,
    store: Res<DiagnosticsStore>,
    mut record: ResMut<PerfRecord>,
    mut last_fixed: Local<Duration>,
    mut last_at: Local<f64>,
    mut meshes: MessageReader<AssetEvent<Mesh>>,
    mut images: MessageReader<AssetEvent<Image>>,
    limit: Option<Res<visual::frame_limit::FrameLimit>>,
) {
    let elapsed = fixed.elapsed();
    let fixed_ticks = (elapsed.saturating_sub(*last_fixed).as_secs_f64()
        / fixed.timestep().as_secs_f64())
    .round() as u32;
    *last_fixed = elapsed;
    let process_gib = store
        .get(&SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE)
        .and_then(|d| d.value())
        .unwrap_or(0.);
    let stats = record.region.change_and_reset();
    let total = GLOBAL.stats();
    // (A reallocation's change is already in the two totals.)
    let heap_bytes = total.bytes_allocated as i64 - total.bytes_deallocated as i64;
    let (meshes_added, meshes_modified) = count(&mut meshes);
    let (images_added, images_modified) = count(&mut images);
    // (The frame limiter can advance the clock by one tick, so the frame's
    // real length comes from the wall clock.)
    let at_ms = record.started.elapsed().as_secs_f64() * 1e3;
    let frame_ms = at_ms - *last_at;
    *last_at = at_ms;
    let row = Row {
        at_ms,
        frame_ms,
        slept_ms: limit.map_or(0., |l| l.slept.as_secs_f64() * 1e3),
        paused: virt.is_paused(),
        fixed_ticks,
        entities: entities.count_spawned(),
        process_gib,
        allocations: stats.allocations + stats.reallocations,
        allocated_bytes: stats.bytes_allocated + stats.bytes_reallocated.max(0) as usize,
        heap_bytes,
        meshes_added,
        meshes_modified,
        images_added,
        images_modified,
    };
    record.rows.push(row);
}

/// `KH2RW_GPU_ALLOC_REPORT=1`: every 600 frames, the GPU allocator's live
/// memory blocks and its largest allocations by label, on stderr, so the
/// driver memory a process commits can be attributed.
fn gpu_alloc_report(
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
    mut frame: Local<u32>,
) {
    *frame += 1;
    if *frame % 600 != 0 {
        return;
    }
    let Some(report) = device.and_then(|d| d.wgpu_device().generate_allocator_report()) else {
        return;
    };
    const MIB: f64 = (1u64 << 20) as f64;
    let mut sizes: std::collections::BTreeMap<u64, u32> = Default::default();
    for b in &report.blocks {
        *sizes.entry(b.size).or_default() += 1;
    }
    let mut by_name: std::collections::HashMap<&str, (u64, u32)> = Default::default();
    for a in &report.allocations {
        let e = by_name.entry(a.name.as_str()).or_default();
        e.0 += a.size;
        e.1 += 1;
    }
    let mut names: Vec<_> = by_name.into_iter().collect();
    names.sort_by_key(|(_, (bytes, _))| std::cmp::Reverse(*bytes));
    eprintln!(
        "gpu_alloc frame {}: allocated {:.1} MiB, reserved {:.1} MiB, {} blocks {:?}",
        *frame,
        report.total_allocated_bytes as f64 / MIB,
        report.total_reserved_bytes as f64 / MIB,
        report.blocks.len(),
        sizes
            .iter()
            .map(|(s, n)| format!("{n}x{:.0}MiB", *s as f64 / MIB))
            .collect::<Vec<_>>()
    );
    for (name, (bytes, n)) in names.iter().take(30) {
        eprintln!("  gpu_alloc {:8.2} MiB {n:5}x {name}", *bytes as f64 / MIB);
    }
}

fn write_record(mut exit: MessageReader<AppExit>, mut record: ResMut<PerfRecord>) {
    if exit.read().count() == 0 || record.written {
        return;
    }
    record.written = true;
    let path = record.dir.join("frames.csv");
    let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("perf record {}: {e}", path.display());
            return;
        }
    };
    let mut out = BufWriter::new(file);
    let _ = writeln!(
        out,
        "at_ms,frame_ms,paused,fixed_ticks,entities,process_gib,allocations,allocated_bytes,\
         heap_bytes,meshes_added,meshes_modified,images_added,images_modified,slept_ms"
    );
    for r in &record.rows {
        let _ = writeln!(
            out,
            "{:.3},{:.4},{},{},{},{:.4},{},{},{},{},{},{},{},{:.4}",
            r.at_ms,
            r.frame_ms,
            u8::from(r.paused),
            r.fixed_ticks,
            r.entities,
            r.process_gib,
            r.allocations,
            r.allocated_bytes,
            r.heap_bytes,
            r.meshes_added,
            r.meshes_modified,
            r.images_added,
            r.images_modified,
            r.slept_ms
        );
    }
    let _ = out.flush();
    eprintln!(
        "perf record: {} frames in {}",
        record.rows.len(),
        path.display()
    );
}

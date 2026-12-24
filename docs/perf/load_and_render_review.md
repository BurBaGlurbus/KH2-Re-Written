<h1 align="center">Faster loads, simpler Rust and sharper graphics</h1>

<p align="center">
  <b>A review of loading, code design and graphics, with an order of work and how to measure it.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="baseline.md">Baseline</a> ·
  <a href="results.md">Results</a> ·
  <b>Load and render review</b>
</p>

**KH2 Re-Written · Engineering review · 14 December 2026 · T1304P**

The best starting point is the **time from choosing a destination to seeing a complete, controllable scene**. A quicker map decoder helps only when it finishes too late for the transition. This project also spends time opening files before its worker starts, assembling the room after that worker finishes, and doing first-use work after control returns. Measure those intervals separately.

I would first uncouple nearby-room preparation from the full package preload, repair the read-ahead queue, and move the remaining door setup off the frame thread. For graphics, the field **already uses 4× MSAA when enabled below 200% scale**. Make its effective state visible, verify the multisampled passes and address texture shimmer separately. Keep the existing presentation available for comparisons.

This is a design review of the working tree based on `ad8bd66bcc28`, including local changes present during review. It covers Steam KH2 Final Mix on Windows, the Rust 1.99.0 workspace, Bevy 0.19.1 and wgpu 29.0.4. No gameplay, configuration or renderer changes were applied. No fresh installed-game timings are claimed.

**Read by goal** · [Order of work](#1-what-to-change-first) · [Evidence](#2-what-the-numbers-say) · [Timing](#3-measure-the-wait-the-player-sees) · [Startup](#4-start-playing-without-reading-every-package) · [First field](#5-overlap-the-first-field-load) · [Doors](#6-get-file-opens-off-the-door-frame) · [Queue](#7-fix-read-ahead-ownership) · [First ticks](#8-prepare-the-first-ticks) · [Data](#9-cut-repeated-reads-and-allocations) · [Simplification](#10-simplify-ownership-and-control-flow) · [MSAA](#11-make-msaa-predictable) · [Passes](#12-protect-the-custom-render-passes) · [Image quality](#13-improve-texture-quality-and-frame-pacing) · [Experiments](#14-run-a-controlled-comparison) · [Delivery](#15-ship-in-small-reversible-changes)

The [companion Rust examples](load_examples.rs) run without Bevy or any game files. They exercise a replacement queue, an AA decision, a timing equation and mip packing. Code marked **sketch** in this document illustrates integration with proposed helpers. I also type-checked the format capability helper against wgpu 29.0.4. The gameplay integration remains proposed. See [the check record](../tasks/T1304P-load-and-render-review.md).

## 1. What to change first

| Order | Change | Player-visible result to test | Evidence and effort | Keep it only if |
|---|---|---|---|---|
| 1 | Record request, worker, install, draw and control separately | Explain a slow door or start from one log | Missing boundaries in current code · small | Profiling off stays cheap and logs distinguish fallback from hits |
| 2 | Repair repeated map requests and reject stale results | A revisited exit can still be ready, including after Shift+R | Queue failure reproduced in isolation · medium | No stale handoffs, no lost jobs, bounded memory |
| 3 | Split startup sweep from selective preparation | Fast launch with next-room help still available | Settings are coupled · small to medium | Title and first field improve together on representative hardware |
| 4 | Move index opens out of `AreaSource::fork` on the caller | Smoother first frame of the closing transition | Synchronous code path · medium | Lower request-frame tail latency with identical adopted state |
| 5 | Overlap independent field reads, remove redundant joins and copies | Shorter title or world-map to field wait on a miss | Dependency inspection · medium | First control improves and memory peaks stay within budget |
| 6 | Compare automatic Windows trimming with skipping it at doors | Fewer long frames on entry | Prior measured stalls · small | Tail latency improves without unacceptable memory pressure |
| 7 | Prepare the active command sheet, ambient clip and first effect pages | Fewer hitches just after opening | Older traces plus current call sites · medium | First 120 ticks improve without delaying control or audio onset |
| 8 | Give the field camera an explicit AA policy and capability check | Honest setting, reliable edges, safe fallback | Current behavior plus an earlier crash · small to medium | Every render pass passes the matrix below |
| 9 | Prewarm only proven pipeline misses and trial native texture uploads | Lower time to first complete image, less upload traffic | Trace lead and bandwidth arithmetic · large | Real wall time improves, colors and material behavior are preserved |

“Small” means a local edit with focused tests. “Medium” crosses a loader or schedule boundary. “Large” needs backend or integration work and a separate rollback. These are estimates of scope. The measurements decide priority after the first pass.

**A sensible first experiment.** Compare four launches with the same destination and settings. Turn the package sweep and selective preparation on and off independently. Today the launcher's single switch cannot produce every combination. If the sweep is off already, its removal saves that player nothing. In that case start with the field dependency graph, fork cost and trim comparison.

**What I would leave alone.** Keep the single host window, the early renderer, GPU skinning, the custom HUD, validated chunk reads, the stable simulation schedule and the existing fade behavior. The repo has already done substantial work in these areas. Do not use a shorter authored fade, late collision, an empty scene, an unready actor or an earlier timestamp as a load-time win.

## 2. What the numbers say

These are **historical observations** from the project's own reports. Different dates, builds, automation and background loads make them unsuitable for adding together or claiming a current speedup.

| Question | Evidence | Engineering implication |
|---|---|---|
| How much of a door is exposed? | [T357](../tasks/T357-black-hold-guard-spark.md) measured 242–635 ms of worker time across 16 warm areas and 4–31 ms on the main thread. The then-tested closing iris lasted 1,183 ms. | Much of that worker time was already hidden. Re-measure the current transition modes individually. |
| Did earlier loader work matter? | [T431 results](results.md#lighter-loads-t431) show Station Plaza first frames of 5.6, 5.9, 4.9 s before and 4.2, 4.1, 3.9 s after. The median difference was 1.5 s. | Repeated reads and allocation are worth counting. This older change is already in the code. |
| Is shader startup a real lead? | [T1066](../tasks/T1066-gpu-memory-and-thrown-away-work.md) saw a roughly 2 s blocking blit wait in a trace. Three compilation threads did not show a repeatable win. | Find the exact wait and queue ahead of it on the current backend. A single trace gives no typical duration. |
| Why measure more than p99? | [T313](../tasks/T313-memory-and-resize.md) recorded unchanged 17.16 ms p99 with a new 74 ms frame and 46–53 ms door frames. T1066 later saw 70–190 ms trim stalls. | Record maximums and per-transition windows alongside percentiles. |
| What happens after arrival? | [T1083](../tasks/T1083-area-enemy-hitches.md) traced an approximately 85 ms first area tick. Command layout was around 10 ms, ambient decode 23 ms and two effect pages around 13 ms each. | Verify the same paths now. Mission preparation already changed in T1083. These spans do not account for the whole tick. |
| How expensive is a memory regression? | [T1066 results](results.md#gpu-memory-and-thrown-away-work-t1066) show Twilight Town GPU peak falling from 780 to 591 MiB and median commit from 1,570 to 1,398 MiB. AA was off. | A graphics setting or speculative cache can spend a meaningful portion of those savings. Test separately. |
| Which recent changes affect the plan? | [T1290](../tasks/T1290-captures-next-door.md) adds speculative capture work. [T1300](../tasks/T1300-mod-hot-reload.md) changes live replacements. [T1301](../tasks/T1301-debug-enemies-window.md) adds a preview camera. [T1302](../tasks/T1302-debug-model-panel.md) extends the preview and fixes camera selection. | Account for CPU contention, old decoded assets and camera eligibility. |

### What was inspected in this checkout

A recursive count of `*.rs` using UTF-8 text and `splitlines()`, including tests, comments and local work, gives a sense of scope. This is a snapshot, and the rows overlap where indicated.

| Directory | Files | Physical lines | Lines containing `Library::open(` |
|---|---:|---:|---:|
| `source/main/src` | 272 | 175,635 | 97 |
| ↳ `test_room` inside main | 161 | 114,334 | 76 |
| `source/visual/src` | 96 | 56,855 | 0 |
| `source/data/src` | 119 | 46,416 | 13 |
| `source/game` | 177 | 86,357 | 3 |
| `source/audio` | 6 | 1,305 | 0 |
| `validation` | 3 | 535 | 0 |

The checkout was being edited during review, including debug preview work. The field accounts for about 65% of main's source lines. The count of calls is a search aid. It says nothing about execution frequency. I traced the loader, area transitions, asset lookup, audio preparation, settings and render paths and sampled the surrounding systems. Generated tables and unrelated gameplay rules were outside the line-by-line review.

## 3. Measure the wait the player sees

### The current path

```text
launcher → source selection and checks → optional package sweep → next part
host     → start_job ── prepare on a worker ──────┐
         → app and renderer startup ──────────────┴→ enter → PartStartup
                                                     ↓
                                          first app frame → GPU work
                                                     ↓
                                    complete picture and control

door     → request → fork and open indexes → worker → result ready
              └────────── closing transition ───────────┘
                        join when ready → adopt → spawn → opening → play
```

The diagram shows dependencies. Actual overlap varies by route. In [host.rs](../../source/main/src/host.rs) `run` starts a part job before constructing the app, and `swap_parts` can reuse an exact prefetch. `first_frame` runs in Bevy's `Last` schedule. It measures application progress, which can precede submission, presentation and a visible scene. The host's `started` for an initial run is set after constructing the app. Use the process marker for launch latency.

[load_timer.rs](../../source/main/src/load_timer.rs) already provides `KH2_LOAD_TIMES` for sequential stage marks and `KH2RW_TRACE` for handovers. The former measures time since the previous mark on that timer. The latter opens and appends a file at each mark using wall time. Preserve both. Use a monotonic origin for new spans and batch their output off the frame thread.

[room_area.rs](../../source/main/src/test_room/room_area.rs) logs `worker_ms`, `main_decode_ms` and `main_total_ms`. The worker clock starts after the fork. The main clock starts after the wait and its total is emitted before later state resets, opening and GPU work. [perf_report.py](../../tools/perf_report.py) currently turns a missing worker value into zero. An inline fallback can look extremely fast in that column.

### A better trace contract

Use one monotonically increasing request ID from the instant a destination is requested. Carry it through the job, part or area and render extraction. Give speculative work its own ID and link it to the adopted request. Keep program names and bounded enums in aggregate output. Put run logs, timings with identifying detail, traces and screenshots in private storage outside the checkout.

| Milestone | Hook | What it establishes |
|---|---|---|
| `request` | `main.rs` process mark, `host::ask` or entry to `start_area_job_with` | Start of the corresponding wait |
| `source_ok` | Successful selected-source check | Admission cost, separate from reads |
| `fork_done` / `worker_begin` | Before thread creation and first line of worker | Caller time and scheduling delay |
| `map_take` | `read_ahead::take` | Ready hit, waited hit, miss, expired wait, disabled or stale |
| `prepared` | Worker return, also on failure | When the data actually became available |
| `closed` | Transition reaches its hold point | End of permitted overlap |
| `adopted` / `spawn_queued` | After state adoption and command generation | Traversal and spawn cost only |
| `ready_draw` | Render world confirms the same view revision, required pipelines, meshes and images available | Candidate first complete frame |
| `submitted` | Render-side frame marker, linked to the request | Submission proxy. Validate physical visibility separately. |
| `control` | First ordinary input accepted in the correct area, or first menu input accepted | Actual interaction milestone |
| `first_120` | Next 120 simulation ticks with their rendered frames | First sounds, effects, encounters and other deferred hitches |

For a noninteractive cutscene use first valid event advance and audio onset instead of field control. For an immediate jump without a closing phase use the request as `closed`. Keep time to first visible motion separate from time to full opacity.

**Sketch for [load_timer.rs](../../source/main/src/load_timer.rs).** Capture the request start on the caller. Pass a copy of the same clock to workers. Allocate the bounded queue at diagnostic startup. Flush the writer at shutdown and mark an interval incomplete if events were dropped.

```rust
#[derive(Clone, Copy)]
struct LoadClock {
    id: u64,
    start: std::time::Instant,
}

struct Mark {
    request: u64,
    label: &'static str,
    elapsed_us: u128,
}

impl LoadClock {
    fn mark(&self, label: &'static str, out: &std::sync::mpsc::SyncSender<Mark>,
            dropped: &std::sync::atomic::AtomicU64) {
        let mark = Mark {
            request: self.id,
            label,
            elapsed_us: self.start.elapsed().as_micros(),
        };
        if out.try_send(mark).is_err() {
            dropped.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
```

**Sketch for the report reader.** Preserve a missing measurement explicitly and retain the current area's world and ordinal. Distinguish a missing property in an older log from a known inline load in the new schema.

```python
worker = e.get("worker_ms")
out["area_loads"].append({
    "world": e.get("world"),
    "area": e.get("area"),
    "path": e.get("load_path", "unknown"),
    "worker_ms": None if worker is None else round(worker, 2),
    "main_total_ms": e.get("main_total_ms"),
})
```

### Estimate the upper bound before optimizing

For one worker and a serial install, additional wait past closure is approximately `max(0, prepared − closed) + install`. Both timestamps share an origin. Add separate measured render and input intervals if they are on the path. For multiple workers use the latest required completion. Never sum concurrent stage durations into wall time.

| Synthetic example | Closed | Prepared | Install | Exposed time | What saves time |
|---|---:|---:|---:|---:|---|
| Early | 500 ms | 220 ms | 12 ms | 12 ms | Reducing install by 5 ms saves 5 ms. Faster decoding saves zero here. |
| Late | 500 ms | 610 ms | 12 ms | 122 ms | Moving preparation 90 ms earlier saves up to 90 ms. |
| Immediate | 0 ms | 220 ms | 12 ms | 232 ms | Work finished before the request has real value here. |

The first two cases are covered by `only_unhidden_work_extends_the_hold` in the companion. This model excludes queueing after the worker, GPU submission, frame quantization and display scanout. The observed request-to-control span remains the decision metric.

## 4. Start playing without reading every package

[launcher.rs](../../source/main/src/launcher.rs) near `PRELOADED.swap` waits on a preload screen when selected. [preload.rs](../../source/main/src/preload.rs) picks the last record per hash, merges gaps up to 1 MiB and reads package spans in 4 MiB chunks. This primes the OS file cache. A successful sweep neither guarantees residency later nor constructs the room's meshes or clips.

The preparation of the plan itself is synchronous. `start` calls `records`, `spans` and `within` before launching its reader. The budget is derived from total physical memory less 6 GiB, with an unlimited fallback when unknown. `within` skips a merged span that will not fit and keeps considering later spans. That can skip the most valuable early data. Android already has a zero sweep budget.

The important coupling is `preload::wanted()`. It also gates neighbor map reads, sound warming, parts of cutscene preparation and the world-map landing preview. Players who avoid a large startup read can lose the smaller, timely preparations too. Drive and other independent background work still exist.

### Separate three decisions

| Proposed mode | Upfront sweep | Selective preparation | Use |
|---|---|---|---|
| Minimal | Off | Off for these optional jobs | Low memory and comparison baseline |
| Nearby | Off | Current area first, then selected neighbors and landing | First candidate for everyday desktop play |
| Full | Existing sweep, cancellable | Same as Nearby | Users who explicitly choose a longer launch, measured separately |
| Sweep only | On | Off | Diagnostic control to isolate file-cache effects |

**Sketch for [launcher/install.rs](../../source/main/src/launcher/install.rs) and `preload.rs`.** Add an optional mode so old files remain readable. Preserve both existing choices and the unset state that triggers onboarding. Use one effective policy for the process. Pass the selected mode explicitly to developer child processes. Keep `KH2RW_PRELOAD` as a compatibility input where no new option is supplied.

```rust
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum LoadMode { Minimal, Nearby, Full }

fn load_mode(new: Option<LoadMode>, old: Option<bool>) -> Option<LoadMode> {
    new.or_else(|| old.map(|full| {
        if full { LoadMode::Full } else { LoadMode::Minimal }
    }))
}

impl LoadMode {
    fn sweep(self) -> bool { matches!(self, Self::Full) }
    fn nearby(self) -> bool { matches!(self, Self::Nearby | Self::Full) }
}
```

1. In the launcher branch, call `preload::start` only for `sweep()`. Tie the “already swept” state to the selected session if the launcher can change roots. Keep cancellation effective at each read. Record incomplete sweeps separately from completed ones.
2. In [area/read_ahead.rs](../../source/main/src/area/read_ahead.rs), [world_landing.rs](../../source/main/src/world_map/world_landing.rs), [room_sound.rs](../../source/main/src/test_room/room_sound.rs) and [cutscene.rs](../../source/main/src/cutscene.rs), use `nearby()` plus existing platform and diagnostic restrictions. Do not cache a mutable preference in a `OnceLock`.
3. Keep a current-area job ahead of speculative work. Start one neighboring map once the active upload queue has drained and recent frame times are stable. Suspend optional work while a door, landing or new battle needs the same resources. Begin with a single speculative job and compare against today's fixed delays.
4. For Full, run index planning on its worker. Use a “planning” state until the byte denominator is known. If a budget is unknown, fall back to a conservative, measured limit or skip. Avoid an unlimited sweep by accident. Preserve package precedence and checked range arithmetic. A file-cache read must never count toward session validation.
5. Measure the fraction of warmed bytes consumed before eviction or handover. Count bytes read, useful bytes, bytes discarded, extra CPU time and peak commit. Remove a heuristic if it merely shifts the delay to the first active room.

### Source validation stays on the required path

[ProbeSource::verify_session](../../source/data/src/probe_source.rs) checks the selected executable and indexes against the bound profile, checks package size and time, and uses verified package chunks on schema 2. Older manifests take the full-source route. `open_index_installed` compares fresh index bytes to previously checked bytes or hashes and parses them. `SourceReader::chunk` can reuse a checked chunk locally, or compare newly read bytes with a known verified buffer before hashing. [T080](../tasks/T080-launcher-and-session-check.md) documents why this split exists.

Optimize **around** those checks. Bind and validate every gameplay session. Keep unsupported builds quarantined and fail closed on changes. A remembered folder, matching manifest name, warm OS pages, cached decode, hash printed in a log or matching timestamp cannot admit play. Keep the current audit tools' independent checks. Allow unrelated renderer setup to proceed while the source is being checked. No game payload should be exposed before admission.

I would defer any persistent decoded-data cache until per-session reuse is measured. Its proof obligations include selected-source validation, exact dependency verification before reuse, decoder version, language, replacement order, changed and deleted files, bounded parsing, corruption recovery and a private, disposable directory. A small in-memory cache is a simpler first experiment.

## 5. Overlap the first field load

### The early join limits parallelism

In [room_load.rs](../../source/main/src/test_room/room_load.rs), `load` verifies the source around line 1211, loads actor and equipment, starts area and footstep jobs around 1268–1293, reads a movement record and calls `area_job.take()` followed by `join` around 1315. Only after that join does it read the battle archive and start the other background jobs. A comment above the worker still suggests that it overlaps the character kit.

The early join has a real dependency. The area's programs and save state select party members. Those members feed face sheets, limits and party loading. Capture motions also come from spawns and point objects before `character_kit::load_kit`. Moving the entire join below the kit would break that dependency.

| Work | Earliest safe candidate | Must wait for |
|---|---|---|
| Area source, room, scripts | Verified source and resolved destination | Applied progress, entrance and program overrides |
| Footstep archive | Known world, admitted source | Active floor material selection happens later |
| Battle archive | Validated config and admitted source | Actual archive lookup and replacement rules |
| Battle-only tables | Battle and system bytes | Audit for party or world-dependent branches before moving |
| Effect sources | Effect configuration and player name | Check the reader's global state and mod context first |
| Camp, journal and configured music bank reads | Battle, system and locators | Check transitive party dependencies. Journal currently follows camp. |
| Faces and party limits | Final party names | Party overrides, order, managed-party rules and guests |
| Character kit | Limits, summons and area capture requests | Exact requested motion set |
| Main installation | All mandatory outputs and current request identity | Event order, no partial simulation state |

**First patch.** Keep the existing area start. Move only `read_archive(source, &config.battle)` into its overlap window, immediately before the area join. Store its result until the area has joined so that a simultaneous failure still reports the original area error first. The caller doing the read is already the part-preparation thread on the host path. No extra worker is required.

```rust
// Sketch inside load. Keep movement parsing and other validation intact.
let battle_result = read_archive(source, &config.battle);
let early_area = match area_job {
    Some(job) => Some(job.join().map_err(|_| "area load thread panicked")??),
    None => None,
};
let battle = battle_result?;
// Resolve the party from early_area before starting any party consumer.
```

**Second patch.** Measure `battle read`, `area join wait`, `effects read` and `background join wait` separately. If the area join still dominates, start the proven-independent effect work earlier. Use scoped threads or a join guard so every exit resolves started jobs. The current `start_background` performs camp, then journal, then the two bank reads on one thread. It reads bank bytes here. Treat later PCM decode as its own stage.

**Overlap arithmetic.** Suppose the area needs 850 ms and the battle read needs 140 ms with no contention. Serial execution takes 990 ms. Perfect overlap takes 850 ms. If simultaneous disk reads stretch the area work to 1,040 ms, the experiment loses 50 ms. Test a slow drive as well as a warm SSD. Report the whole interval and CPU time.

### Avoid copying archives into each worker

`start_background` calls `battle.to_vec()` and `system.to_vec()`. The limits branch clones the battle buffer again. Share immutable bytes. Start with `Arc<Vec<u8>>` to move the existing buffer without making another payload-sized allocation. Convert consumers to `&[u8]` where possible. An `Arc<[u8]>` is also reasonable when the producer already returns that layout.

```rust
// Sketch. Adjust the Background constructor to own these two handles.
let battle = std::sync::Arc::new(battle_result?);
let system = std::sync::Arc::new(system_bytes);
let background = start_background(
    source, battle.clone(), system.clone(), &config,
);
let ability_input = battle.as_slice();
```

Alternatively, borrow both slices in `std::thread::scope` if the joins fit a small scope. Prefer that when possible. Sharing the full archive may retain it longer than a compact decoded product, so release handles once the last consumer completes. Count peak live bytes as well as allocations.

### Delete the impossible late join

The later `match (room, early_area, area_job)` near 1624 contains another `Some(job)` arm. The unconditional earlier `take()` already drained the slot and nothing repopulates it. Use a single owning result after the join. Preserve the existing arena, explicitly selected room and installed-area paths.

```rust
// Sketch after party and capture consumers have finished borrowing early_area.
let (room, mut area_load) = match (room, early_area) {
    (Some(room), None) => (room, None),
    (None, Some((room, src, loaded))) => (room, Some((src, loaded))),
    (None, None) => return Err("no room loaded".into()),
    (Some(_), Some(_)) => return Err("conflicting room inputs".into()),
};
```

For a stronger long-term shape use `enum Destination { Standalone(LoadedRoom), Area { ... } }`. Add accessors for area-only borrows. Keep arena mesh ownership beside its standalone room. A type that admits only valid states removes both defensive branches and makes the order readable.

### Stop constructing throwaway collision data

Near 1638 the loader builds `TriangleWorld` and calculates counts. Installed areas then select `RoomWorld::Map(MapWorld::new(a.take_collision()))`. The triangle world is discarded on this route. The loader also scans surface flags, bounds, levels, weapon vertices and constructs an extensive JSON admission record.

* Build the triangle representation for the standalone route and for a diagnostic consumer that genuinely needs it. Check the exact semantics of `counts()` before replacing it with a counter. Preserve diagnostic output when requested.
* Keep `floor_levels` for standalone spawn selection without explicit coordinates. Areas use their authored position and yaw. Avoid sorting levels when no consumer requires them.
* Fold weapon bounds over the existing vertex iterator without collecting `weapon_points`. Preserve evaluation order, finite checks and empty-input behavior.
* Before making the admission summary lazy, trace every consumer including tests, logs, inspectors and any host hooks. Split mandatory validation from optional formatting. Compare full old and new diagnostics on a synthetic fixture and compare the selected collision and spawn state separately.

## 6. Get file opens off the door frame

### The part the current timer misses

[start_area_job_with](../../source/main/src/test_room/room_area.rs) calls `source.fork()` on the caller before spawning the thread. [AreaSource::fork](../../source/main/src/area/loading.rs) opens a new `Library` and clones progress, objects, indexes, kind metadata, treasures, pieces, commands and other state. [Library::open](../../source/data/src/path_lookup.rs) opens all six checked indexes. Fresh file reads and package metadata checks may therefore occur during the request frame even when the rest of the transition is smooth.

The same method is useful for speculative readers. Avoid replacing all forks at once. Start with the door path and measure the frame before the first `worker_ms` entry.

**Sketch for [area.rs](../../source/main/src/area.rs) and `area/loading.rs`.** Extract two responsibilities. Bind immutable decoded tables once per admitted session and mod revision. Make a snapshot of the mutable inputs at the same point the old fork captured them. Do the fresh checked opens on the worker.

```rust
struct AreaTables {
    objects: Vec<objentry::ObjectEntry>,
    object_index: std::collections::HashMap<u32, usize>,
    // Move more tables here only after checking all writers.
}

struct AreaInput {
    source: std::sync::Arc<ProbeSource>,
    tables: std::sync::Arc<AreaTables>,
    state: ForkState,  // proposed owned progress, RNG, kind metadata and music state
    revision: Revision,
}

impl AreaInput {
    fn open(self) -> Result<AreaSource> {
        let library = Library::open(&self.source)?;
        Ok(AreaSource::from_snapshot(self, library))
    }
}
```

The proposed `ForkState` keeps `kind_base = old.kind_base + old.kinds.len()`, `kind_index`, `kind_programs`, `rng`, `last_pair` and the other fork-specific fields. Start with exact copies if sharing is uncertain. The new fork's list of newly loaded kinds starts empty. Preserve the existing `adopt` behavior and verify the base in release builds before mutation. A stale fork must never append to a changed actor catalog.

```rust
// Sketch at the existing start_area_job_with call site.
let input = source.snapshot(revision);
let started = std::time::Instant::now();
std::thread::Builder::new().name("area load".into()).spawn(move || {
    let mut fork = input.open().map_err(|e| e.to_string())?;
    let (room, next) = fork.load(world, area, entrance, programs)
        .map_err(|e| e.to_string())?;
    Ok::<_, String>(PreparedArea {
        revision, room, next, fork, programs, elapsed: started.elapsed(),
    })
})
```

The sketch omits existing enemy preparation to highlight ownership. In the patch, preserve `enemy_prepare::area_loaded` at the correct stage. Make that output request-scoped or guard its publication too. A stale job must not publish side effects before the main adoption check. Start the outer request clock before `snapshot`.

### Preserve the full request on failure

`start_area_job_with` accepts program overrides and degrades to `None` on a failed fork or thread start. The inline branch in `area_transition` calls `load(..., [-1; 3])`. At this boundary an explicit request can lose its overrides. Verify reachability for each caller, then store the full request in the transition even if a worker cannot start. Do not silently retry an integrity failure as a default destination.

```rust
#[derive(Clone, Copy)]
struct AreaRequest {
    id: u64,
    world: u8,
    area: u8,
    entrance: u8,
    programs: [i16; 3],
    revision: Revision,
}

fn load_requested(src: &mut AreaSource, r: AreaRequest)
    -> Result<(LoadedRoom, LoadedArea)>
{
    src.load(r.world, r.area, r.entrance, r.programs)
}
```

Use this helper in both paths. If thread creation fails, log `inline_spawn_failure` and preserve the request or retry on a bounded existing worker. If a checked open or decode fails, preserve the current rejection behavior. Keep the old room alive until the candidate is valid. Exercise forced thread-start failure, explicit program IDs, a reload during preparation, a failed read, two quick doors and a jump to a different world.

### Reduce the install frame

`area_transition` already checks `is_finished()` before joining a live job. Keep that. Measure retirement of old entities, asset insertion, mesh construction, texture allocation, spawn command generation, application of deferred commands and first GPU upload separately. A small `main_total_ms` can coexist with a slow subsequent frame.

* First move pure CPU vertex conversion, attribute packing and static image preparation into owned worker outputs. Keep `Assets<T>` mutation and entity creation on their current schedules.
* Stage a new area's assets under its request ID if measured insertion spikes remain. Apply a per-frame byte and elapsed-time budget only to work safe to stage. Retire canceled handles. Count simultaneous old and new resources in the peak.
* Commit collision, progress, party, spawn state and input gates together in the existing order. Keep the last image until the correct scene is ready. Retain event-first black handovers, mode-specific fades, and the original suppression of held buttons. Avoid a universal extra wait for all background jobs.
* Confirm that staged uploads finish early enough to help. Incremental work can spread a single 25 ms frame into an extra full second of loading if its budget is too small.

## 7. Fix read-ahead ownership

### Reproduced planning failure

[area/read_ahead.rs](../../source/main/src/area/read_ahead.rs) is already a useful cache. It hands off map-only results and evaluates the current scripts at the door. It caps neighbors at six, estimates a budget up to 512 MiB, waits 2.5 s initially and rests 300 ms between maps. A ready hit moves the data. A queued miss lets the door decode it. A reading hit currently waits on a condition variable.

There is a specific failure in `want` and `read`. The queue belongs to one generation, but a queued slot can survive into the next generation.

| Step | Slot A | Slot B | Reader permitted to claim work |
|---|---|---|---|
| `want([A, B])` | Queued | Queued | Generation 1 after settling |
| Repeat the same call before the reader claims A | Queued | Queued | Generation 1 is now obsolete |
| New `want` skips existing keys and returns with an empty new queue | Queued | Queued | None |
| Enter B | Queued | Removed by `take` | Door decodes B on demand |

**Synthetic result.** Using the checkout's cache definitions and `want` through queue construction, I substituted a list of scheduled queues for thread startup, stubbed the source and enabled the feature. Two calls before any claim produced `epoch=2 queues_started=1 valid_queues=0 pending=2`. The reader's generation guard rejects the old queue. This demonstrates a lost prefetch opportunity. Actual frequency in gameplay is unmeasured. A queued slot falls back at the door, so this sequence alone does not hang the game.

### Small fix or lasting fix

**Small patch sketch.** Rebuild the new reader's queue from all still-queued wanted keys, including retained entries. Keep an in-progress decode if it still belongs to the same source and mod revision. Restore its order membership when a previously unwanted read becomes wanted again. Eliminate duplicates before enforcing the limit.

```rust
// Under the existing cache mutex, after retiring unwanted entries.
// wanted is an ordered, unique list of keys for the active revision.
cache.order.clone_from(&wanted);
let mut queue = Vec::new();
for k in wanted {
    let slot = cache.slots.entry(k.clone()).or_insert(Slot::Queued);
    if matches!(slot, Slot::Queued) {
        queue.push(k.1);
    }
}
```

This fixes the lost queue but repeatedly restarts the settling delay. If the wanted list and revision are unchanged, keep an existing live reader. Track whether a worker actually started, so a failed spawn can be retried. Make creation failure release or retry all queued work. Record a miss when the door falls back.

**Preferred design.** Give each active session one low-priority reader and an ordered list of desired maps. Update the list under a short lock. Have the reader claim the next queued item from the current list after every completion. Use a condition variable for new work and shutdown, with a timed wait for pacing. Decode outside the lock. No obsolete queue of names can be left on a sleeping thread.

The [executable model](load_examples.rs) shows the entire state transition. Its `plan` retains current keys, `claim` creates a unique ticket, `finish` accepts only the matching slot, and `take_or_expire` revokes a late job. A production completion needs all these checks.

```rust
// Extract of the proposed publication guard. "bytes" is the accounted size.
if job.revision != self.revision
    || self.slots.get(&job.name) != Some(&Slot::Reading(job.serial))
{
    return false;
}
let remaining = self.budget.saturating_sub(self.held());
if let Some(size) = bytes.filter(|&size| size <= remaining) {
    self.slots.insert(job.name, Slot::Ready(size));
    true
} else {
    self.slots.remove(&job.name);
    false
}
```

The model is deliberately single-threaded. In the engine, wake all waiters on success, failure, panic, cancellation, timeout and shutdown. Use a completion guard that owns the ticket. Remove the matching slot on early exit. Drop expensive discarded payloads outside the mutex. A finite wait uses the original deadline across spurious wakeups. On expiry let the demand path own the request and discard any late result. Avoid duplicate work until there is evidence the reader has stalled.

### Session, mod and request identities serve different purposes

The current map key is `(Arc::as_ptr(source) as usize, name)`. Cache lifetime is global and pointer addresses may be reused after drop. The map queue generation denotes a planning pass. The [mod file table](../../source/data/src/mod_files.rs) has a separate generation that changes in `set`. The map key carries no such value. [Shift+R](../../source/main/src/mods/hot_reload.rs) can replace the table while other jobs are speculative.

| Identity | Changes when | Required behavior |
|---|---|---|
| Admitted session | New selected-source session or root | Destroy the prior cache and cancel its outstanding work |
| Mod revision | Effective replacement table changes, including removal of the final mod | Invalidate affected ready, pending and failed products, including mod-only paths |
| Asset key | Map, language, representation, sampler or decoder inputs differ | Reuse only outputs whose inputs agree |
| Request ticket | Another load supersedes a job for the same key | Late completion cannot overwrite or delete a newer claim |
| Gameplay snapshot | Story, entrance, programs, load image, party or random state differs | Re-evaluate current scripts and adopt only the matching destination |

Capture the table and generation under the same read lock as a consistent snapshot, including the empty table. Prefer passing a handle to that immutable table through worker reads. If a first patch retains global lookup, check the generation before and after work and again at adoption. Never hold the lock during file I/O. Any intermediate publication must also be gated. A process-local monotonic ID is a lifetime key only. It has no authority to verify Steam content.

Apply the same rule to whole-part prefetch. [world_landing::ahead_key](../../source/main/src/world_map/world_landing.rs) already accounts for save and config inputs and intentionally excludes clocks that are refreshed at entry. Include the mod revision and session in the prefetch identity. Clear the “started” suppression when invalidating a landing. Preserve the fresh clock read. [host::swap_parts](../../source/main/src/host.rs) currently matches the request and can replace a handle. Dropping a handle alone leaves the old work running. Add cooperative cancellation between expensive stages and enforce a limit on speculative jobs.

### Keep the memory bound real

`read` checks bytes already held before decoding a map. A large result can carry it past the limit. `estimate` uses raw map and replacement sizes plus twice the texture estimate. It approximates model and mesh costs. Record actual stored buffer capacities, shared owners once, in-flight reservations and peaks separately. A 512 MiB limit on ready maps still leaves the rest of the process and active decodes to account for.

Reserve an estimated amount before expensive work. Check again on completion against all ready entries and other reservations. Reject oversized results or evict the least useful entries. Never evict a current demand result just to retain a prediction. During a door, count old assets, new CPU payloads, GPU staging and the still-live world together. Use the existing [cleanup census](../../source/main/src/test_room/cleanup.rs) to catch growth over repeated A → B → A walks.

## 8. Prepare the first ticks

The first 120 ticks after entry deserve a separate performance budget. A change that wins 200 ms at the loading screen but freezes on the first command, sound or effect is poor trade value. Reproduce [T1083](../tasks/T1083-area-enemy-hitches.md) with current code before selecting the next item.

### Command sheets

[command_layout::follow](../../source/main/src/test_room/command_layout.rs) computes the desired layout, checks the previous name and painted world, looks up the file and loads the sheet when it changes. In a made world, the same borrowed sheet can have a different repaint. The deck tour follows a separate path. Preserve both.

Prepare the base sheet while the selected area's other data is being built. Re-evaluate the key immediately before installing it. Keep the menu reload, repaint event and `hud.updated` in their original order. A missing optional sheet should use the current failure path.

```rust
// Sketch. A prepared sheet is consumed once and never repainted in a shared cache.
#[derive(PartialEq, Eq)]
struct LayoutKey {
    revision: Revision,
    path: String,
    painted_world: Option<u8>,
}

fn choose_sheet(
    prepared: &mut Option<(LayoutKey, Result<Sheet, String>)>,
    wanted: &LayoutKey,
    fallback: impl FnOnce() -> Result<Sheet, String>,
) -> Result<Sheet, String> {
    match prepared.take() {
        Some((key, sheet)) if &key == wanted => sheet,
        _ => fallback(),
    }
}
```

Include the actual language in the resolved path, and a picture revision if the picture can change independently. Resolve party or story-dependent variants at their normal point. For a cheap first trial, warm only the active sheet on a real menu change. Avoid decoding every layout on every door.

### Ambient sound and bank lifetime

[room_sound::play_sounds](../../source/main/src/test_room/room_sound.rs) calls `Banks::warm_fresh`. In [visual/sound.rs](../../source/visual/src/sound.rs), that helper takes the new-bank list, discovers streams on the caller, launches a low-priority thread, sleeps 2.5 s, and then decodes. `Banks::request` uses any completed results and otherwise decodes a missing stream synchronously. A new room can ask for its ambient loop long before that delay expires.

Separate **the first required ambient clip** from **optional neighbor and short-effect warming**. Decode the first stream as soon as the area ID and bank bytes are available. Keep the delayed batch for speculative work. Hand the resolved clip to the banks before the normal request if it arrives in time. Keep synchronous fallback for a true miss in the first experiment. Log duplicate decodes and lateness.

There is also a replacement edge case. `Banks::insert` replaces bytes and clears `asked` entries for that number. The method shown does not evict the corresponding `decoded` entries. `take_warm` checks bank number and asked key. Replacing a bank, then re-requesting the same stream can make an old completion look current. Some callers skip duplicate numbers, so establish reachability in each route. Treat this as a correctness issue to exercise before extending bank lifetime.

```rust
// Sketch in Banks. Keep the source Arc on an outstanding job only.
struct WarmResult {
    number: u16,
    stream: usize,
    input: std::sync::Arc<Vec<u8>>,
    clip: Option<Clip>,
}

fn accept_warm(&mut self, done: WarmResult) {
    let key = (done.number, done.stream);
    let current = self.banks.get(&done.number)
        .is_some_and(|b| std::sync::Arc::ptr_eq(b, &done.input));
    if current && self.asked.contains(&key) {
        self.decoded.entry(key).or_insert(done.clip);
        self.used.entry(key).or_insert(self.requests);
    }
}
```

Using `Arc::ptr_eq` is safe for this lifetime check because the completion still owns the old allocation. A numeric bank revision avoids retaining whole banks in a long result queue. On actual replacement, evict `decoded`, `used` and pending entries for that number, and define the lifecycle of `picks` explicitly. Active mixer voices should keep their own clip handles. Do not pre-run `request` to warm data. It advances random and ordered choices. Decode candidate PCM only. Keep loop points, channel count, rate, bus, placement, fades and voice priority intact.

The current warm batch checks `used > WARM_BUDGET` before another decode. Several concurrent batches have separate budgets, and jobs abandoned on failure or an early break can remain in `asked`. Use one accounting owner for queued, in-flight and retained PCM. Return unstarted jobs to a retryable state. Compare changes in `Banks::main_decodes()` and the census, then verify onset and loops by capture and listening.

### Repeated music and effect work

* In `start_background` compare the two music locators after all overrides. If they resolve to the same verified input, share immutable bytes and a single decoded clip where later consumers agree. Keep two independent mixer voices, gains, pause state and playback cursors. Do not share a consumable `MusicSlot` between two `take` calls. Publish an immutable shared result or fan it out explicitly. Validate single-track areas, a true track change, an interrupted battle and an event handover.
* `decode_music` in `visual/sound.rs` traverses decoded samples to compute peak and RMS statistics. Check all consumers of those statistics. A diagnostic-only scan can become opt-in if audio decisions and exported reports permit it. Preserve a full diagnostic route. Replacing the music backend with streaming should wait until onset and memory traces justify its additional buffer and seek behavior.
* For the first effect draw, log container revision, page ordinal, decode time, upload size and first use. Prepare only pages referenced by initial emitters. Share immutable pixels, but key GPU bindings by texture format, sampler and wrap or clamp on **each axis**. [T235](../tasks/T235-effect-page-address-modes.md) records a prior failure caused by reusing the wrong addressing. Preserve blend order and material flags.
* Keep the existing [mission worker and captures](../../source/main/src/test_room/boss.rs). Earlier preparation must not start the mission before its spawn conditions. Run the same encounter with and without `KH2RW_NO_CAPTURE_AHEAD=1`. Record *arrival* and first eligible reaction, which T1290 left untested. Give immediate area work priority over another adjacent-area kit rebuild.
* In `room_area::area_tick`, opening can wait up to 180 updates for `outfit_pending`. Record that interval separately. If it is material, prepare the exact destination body after the relevant selection is known. Preserve the current failure response until an evidence-backed change is approved. A faster map cannot remove a later wait on the body.

### Windows trimming is an independent experiment

[low_cost.rs](../../source/visual/src/low_cost.rs) schedules a trim after startup and `after_load` resets the countdown to one. [host::enter](../../source/main/src/host.rs) and `area_transition` request it. [audio/memory.rs](../../source/audio/src/memory.rs) calls `K32EmptyWorkingSet` on Windows. The hidden developer launcher has another direct call. Isolate that separate process path in measurements.

Microsoft describes [EmptyWorkingSet](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-emptyworkingset) as removing resident pages. Later access can fault, and [working set behavior](https://learn.microsoft.com/en-us/windows/win32/memory/working-set) distinguishes soft faults from faults requiring storage. Reclaiming resident pages can make a memory column look better without lowering outstanding allocations. Keep the idle verified-chunk release independent.

```rust
// Sketch for a diagnostic branch. Retain today's default until measured.
enum TrimPoint { Startup, Part, Door }
fn should_trim(point: TrimPoint, skip_doors: bool, skip_all: bool) -> bool {
    !(skip_all || (skip_doors && matches!(point, TrimPoint::Door)))
}
```

Store the cause with the pending countdown. Clear a superseded request deliberately. Time the call, record its return value, and track the following 120 ticks. Compare current, skip-doors and skip-all with the same read-ahead policy. Collect private bytes, working set, hard faults, GPU peak, long frames and input stalls on both constrained and roomy PCs. If memory pressure worsens, limit caches first and retain a measured idle-only option. Moving a process-wide trim onto a worker still affects the whole process.

## 9. Cut repeated reads and allocations

### Give the common lookup its own path

[path_lookup.rs](../../source/data/src/path_lookup.rs) already has a fast per-index lookup. `find` currently calls `find_all(name).pop()`. For a single winner this constructs a vector, probes all indexes and retains matches only to drop the rest. Reverse iteration can stop at the first winning package. Preserve `first_ordinal` within each individual index, the mod-only fallback and the public `find_all` behavior.

```rust
// Candidate replacement for Library::find, using the current field types.
pub fn find(&self, name: &str) -> Option<Found> {
    let hash = md5(name.as_bytes());
    self.indexes.iter().rev().find_map(|&(index, ref checked)| {
        let ordinal = checked.inventory.first_ordinal(&hash)?;
        Some(Found { index, ordinal, name_hash: hash })
    }).or_else(|| {
        crate::mod_files::adds(&hash).then_some(Found {
            index: MODS, ordinal: 0, name_hash: hash,
        })
    })
}
```

I compiled the candidate with the checkout’s `find_all` against synthetic index and mod stubs. All 192 cases agreed across 64 six-package presence masks and three queries per mask. This checks winner selection with duplicate ordinals and a synthetic mod fallback. Real hash computation, package decoding and integration were outside that experiment.

Add a property check comparing `find` to `find_all(...).pop()` on generated indexes. Compare all three fields for missing names, first-only, last-only, duplicate packages, duplicate records inside a package, mod-only names, names supplied by both routes and removals. Test ordinary reads and replacement reads. The likely saving is allocation and hash-table probes per hit. It may be small compared with disk or decode time.

### Reuse a reader inside a bounded operation

A library holds independent seekable readers. Reusing one mutable library for sequential work inside a single admitted task is simpler than putting every reader behind a global mutex. Instrument `open_index_installed` first. Count file opens, fresh index bytes, byte-equality hits, chunk-cache hits, chunk reads, SHA work, decompressed bytes and time. Compare the old T431 counts only as historical context.

```rust
// Sketch. Use a task-local reader for related sequential work.
fn prepare_group(source: &ProbeSource, requests: &[AssetRequest])
    -> Result<Vec<Decoded>, LoadError>
{
    let mut library = Library::open(source).map_err(LoadError::index)?;
    requests.iter().map(|request| {
        let found = library.find(&request.path)
            .ok_or_else(|| LoadError::missing(request))?;
        let bytes = library.read_found(&found).map_err(LoadError::read)?;
        decode_one(request, &bytes)
    }).collect()
}
```

Preserve existing size limits, optional versus required behavior and fallback policy. Keep independent readers for truly parallel work. Do not share a seek cursor across workers or cache an unchecked ordinal. Check which open boundaries are themselves required by the source policy before reducing them. Never satisfy a fresh verification contract from pointer identity.

### Choose the narrowest useful cache

| Product | Owner and key | Eviction or invalidation |
|---|---|---|
| Checked chunk | Current verified reader and expected identity | Existing local limit and idle shared release |
| Parsed table | Bound session, table inputs, language, mod generation | Session end or changed dependency |
| Decoded map | Admitted session, effective map and replacement revision | Consumed at entry, plan change or byte pressure |
| Character motion product | Rig, motion sources, external captures, evaluation options and equipment identity | Kit change or bounded idle eviction |
| Sound clip | Bank lifetime and stream number | Replacement or PCM budget, active voices retain independent references |
| GPU texture and sampler | Device lifetime, bytes, layout, format, wrap/filter flags, mip policy | Last owning asset or device replacement |
| Draw pipeline | Exact render key including shader variant, formats, samples and blend state | Device or shader changes, measured variant policy |

Cache expensive pure transformations only after measuring repeat use. Record avoided time weighted by real hits, alongside wasted work, new queue delays and memory. A high hit rate on cheap names can conceal misses on the two slow assets. Avoid unbounded caches of complete rooms, game state, command mutations or generated JSON.

## 10. Simplify ownership and control flow

### Replace a process-global party with an owned roster

[room_input.rs](../../source/main/src/test_room/room_input.rs) holds `FIELD_PARTY: OnceLock<Vec<&'static str>>`. The area loader leaks model-name strings with `Box::leak` and ignores a failed `set`. `party_names` also leaks names while parsing overrides. In a one-window process, another prepared room can retain the first initialized names. A speculative landing may run before the player's chosen landing. This is a static lifetime risk. I have not reproduced a wrong party in gameplay.

Resolve the roster once per prepared room and pass it explicitly to `load_hud`, `start_party_load` and [party_limit::load](../../source/main/src/test_room/party_limit.rs). Audit nested `&'static str` storage through `party_room`. Use `&str` where the name is only read and an owned string or shared handle where it outlives a call.

```rust
#[derive(Clone)]
struct PartyNames(std::sync::Arc<[String]>);

impl PartyNames {
    fn resolve(override_csv: Option<&str>, area: Option<Vec<String>>) -> Self {
        let names: Vec<String> = match override_csv {
            Some(csv) => csv.split(',').map(str::trim)
                .filter(|s| !s.is_empty()).take(2).map(str::to_owned).collect(),
            None => area.unwrap_or_else(|| vec!["P_EX020".into(), "P_EX030".into()]),
        };
        Self(names.into())
    }

    fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}
```

This sketch takes the **already ordered and limited** area list. Keep the current full-party sorting, managed-party limit of three, normal limit of two, environment override precedence and distinction between an empty roster and no area. Mirror current environment parsing for empty and non-Unicode values. A worker should own its copy of `PartyNames` or an owned name when its lifetime exceeds the borrow. Keep gameplay member IDs separate from presentation names.

**Tests that justify the change.** Prepare two areas with different guests in one process. Prepare B speculatively, discard it and enter C. Repeat in reverse completion order. Compare portraits, limits, spawned party, member order, camp models and guest abilities. Then run repeated transitions and confirm that name allocations plateau.

### Split at data boundaries

[room_launch.rs](../../source/main/src/test_room/room_launch.rs) already distinguishes `RoomOptions`, `RoomPart`, `PartLoaded`, `prepare_with` and `install_room`. Extend those boundaries. Avoid replacing them with a new engine framework.

| Function or area | Proposed first extraction | Maintain |
|---|---|---|
| `room_load::load` | `load_destination` returns the owning destination, then `resolve_party` produces input for dependent work | Source verification, error priority, capture ordering |
| `start_party_load` | An immutable `PartyInputs` for shared tables, with member-specific jobs in roster order | Existing joins preserve order even if completion differs |
| `area::loading` | A read-only ARD view for repeated table lookups in `scene_objects`, `area_objects` and `load` | Distinct entrance fallback, story side effects and RNG semantics |
| `room_area::area_transition` | `poll_candidate`, `validate_candidate` and ordered `commit_area` | Full request identity, events, cleanup and held-input behavior |
| `host::swap_parts` and `start_ahead` | One helper for exact prefetch equality, revision and cancellation | Original fade and handover semantics |
| `settings_room::apply_settings` | Separate window, audio and camera policies with independent change detection | An added camera must get current settings despite an unchanged window |
| Debug menu and script host | Extract one pure layout or diagnostic adapter at a time when touched | Keep authored dispatch order, table attribution and current shortcuts |

The goal is that a reader can identify inputs, ownership and commit points in one screen. Use named results when tuples repeat or the caller accesses `loaded.2` and `loaded.1`. Return errors with a stage and bounded reason. Keep optional missing assets distinct from corrupted required inputs, cancellation and worker panic. Continue reporting a visible failure instead of silently generating defaults.

### Make an existing image operation clearer

The strict lint run stopped in [worlds.rs](../../source/data/src/worlds.rs) in `Picture::bled`. The function extends the RGB colors of neighboring pixels into transparent areas to avoid dark rims. It currently clones its known-pixel mask on each of up to eight passes. Each pass must still use only the previous pass's mask. Propagating immediately into later pixels in scan order would change the picture.

```rust
// Sketch. Keep the existing neighbor traversal and integer rounding.
let (pixels, tail) = rgba.as_chunks::<4>();
debug_assert!(tail.is_empty());
let mut known: Vec<bool> = pixels.iter().map(|p| p[3] > 0).collect();
let mut next = known.clone();
for _ in 0..8 {
    next.clone_from(&known);
    let mut changed = false;
    // In the current per-pixel loop, after accumulating sum and count:
    // if let Some(n) = std::num::NonZeroU32::new(count) {
    //     for k in 0..3 { rgba[at * 4 + k] = (sum[k] / n) as u8; }
    //     next[at] = true;
    //     changed = true;
    // }
    if !changed { break; }
    std::mem::swap(&mut known, &mut next);
}
```

Use checked size validation at the decoder boundary. In an isolated Rust harness I applied these substitutions to the existing loop and compared the old and new buffers for six dimensions and twelve alpha patterns, including all-transparent, opaque, diagonal and sparse inputs. All 72 synthetic RGBA comparisons matched. This targets the two lint findings and a repeated allocation. The workspace remains unchanged and the impact on ordinary field loads is unmeasured.

### Reduce per-frame churn selectively

* In `room_sound::play_sounds`, `audio.banks.numbers().contains(&number)` constructs a vector each time a pending bank is examined. Expose `has_bank(number) -> bool` backed by `self.banks.contains_key(&number)`. Avoid parsing the same header twice only after confirming the validation contract of `insert`.
* In `settings_room::apply_settings`, monitor modes are collected before the settings/focus early return. Cache the video modes on monitor addition or change and invalidate on removal, primary-monitor change and relevant display events. Test moving between displays. Do not assume the monitor remains fixed.
* In `area/loading.rs`, a ready read-ahead hit still starts a scoped scenery thread whose hit branch just returns already available fields. Destructure those directly. Spawn the scenery worker only on a miss, preserving the parallel townspeople and music branch. Factor out the shared work before optimizing.
* Replace duplicated “join and panic” blocks with typed stage errors where recovery is meaningful. Handle spawn failure, decode error, panic and cancellation distinctly. Keep mandatory results in request order. Rust's [JoinHandle contract](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html) matters here because dropping the handle detaches the thread.
* Keep fixed simulation ordering explicit. [T1066](../tasks/T1066-gpu-memory-and-thrown-away-work.md) recorded a real one-tick shift when a cleanup removed a `.chain()`. Do not make the entire schedule parallel as a shortcut. Parallelize verified pure work, then apply its results in deterministic order.
* Leave [Cargo profiles](../../Cargo.toml) alone for runtime experiments. The workspace already optimizes selected development dependencies and has a separate `release-lto` profile. Changing the build profile, shader policy and loader together makes attribution difficult.

## 11. Make MSAA predictable

### The current setting already works in the field

**To try the existing path**, open the graphics settings, set render scale to 100% and Anti-Aliasing to On, and inspect the main field scene. A controlled comparison needs the effective camera sample count recorded on the actual device. The source path alone cannot prove a particular GPU run succeeded.

| Location | Current behavior |
|---|---|
| [settings.rs](../../source/visual/src/settings.rs) | `anti_aliasing: bool` defaults to false. Render scales are 50, 75, 100, 125, 150 and 200 percent. Default index 2 means 100%. |
| [room_spawn.rs](../../source/main/src/test_room/room_spawn.rs) | The field camera starts with `Msaa::Off` and order −2. It draws into an image. A separate snapshot camera starts off at order −1. |
| [settings_room.rs](../../source/main/src/test_room/settings_room.rs) | `anti_aliasing(s)` requires the preference and `s.scale() < 2.`. `apply_settings` selects `Msaa::Sample4` or `Off` by camera order. It skips most work if settings and focus match the last application. |
| [screen_compose.rs](../../source/main/src/test_room/screen_compose.rs) and [overlay.rs](../../source/visual/src/overlay.rs) | The field target follows `scaled_target` with an 8,192-texel ceiling on the long side. The snapshot follows the unscaled view. The picture is composed with 2D layers. |
| [world map](../../source/main/src/world_map/setup.rs), [cutscenes](../../source/main/src/cutscene.rs), [flight](../../source/main/src/gummi_flight.rs), [debug preview](../../source/main/src/test_room/debug_menu/preview.rs) | Explicit single-sample camera initialization. Treat these as separate candidates with their own pass and memory tests. |
| [model inspector](../../source/main/src/model_inspector.rs), menu and HUD cameras | Keep single-sample by default for inspection, text clarity and reproducibility. |

At 200%, an On preference can coexist with effective Off. Explain the reason in the display menu and diagnostic log. At 50%, 4× MSAA can improve a silhouette but cannot recover the missing texture and shading detail. Try 100% first.

### Use a camera marker instead of an order test

Camera order specifies composition sequencing. It is a fragile substitute for camera purpose. Introduce a zero-sized `FieldScene` component beside the field camera code. Insert it on the main camera only. If the camera tuple is near Bevy's bundle arity limit, add it with `.insert(FieldScene)` on the spawned entity.

```rust
// Sketch for test_room/settings_room.rs.
#[derive(Component)]
pub(super) struct FieldScene;

#[derive(Resource)]
pub(super) struct FieldCapabilities {
    pub four_samples: bool,
}

pub(super) fn apply_scene_aa(
    settings: Res<SettingsRes>,
    caps: Res<FieldCapabilities>,
    mut cameras: Query<&mut Msaa, With<FieldScene>>,
) {
    let target = if anti_aliasing(&settings.current) && caps.four_samples {
        Msaa::Sample4
    } else {
        Msaa::Off
    };
    for mut samples in &mut cameras {
        if *samples != target {
            *samples = target;
        }
    }
}
```

Register the resource before field startup. Initialize newly spawned cameras from the same policy if settings and capabilities are ready. Run this tiny system after display edits and before camera extraction. Remove the old `camera.order == -2` branch. A newly created camera now gets configured even when the settings object has not changed. Avoid redundant writes because changes can trigger render work.

Keep the saved boolean initially. Use the companion's `FieldAa` result to display one of **Off**, **4× MSAA**, **Off at 200%**, or **Unavailable on this device**. Derive the menu label and applied samples from a single policy. A temporary fallback should not clear the user's preference. The scene can regain 4× when the scale goes back down.

### Check the formats the pass actually uses

The field creates a `Rgba8UnormSrgb` output image. [scene_compositing](../../source/visual/src/effect_draw.rs) describes an sRGB composition mode with an `Rgba8Unorm` main texture. The output image, the working color attachment and a sampled view are distinct. Record `ViewTarget::main_texture_format()` and the resolved output format. Bevy's pinned `CORE_3D_DEPTH_FORMAT` is `Depth32Float`. Use the real formats for every view.

**Sketch for the visual crate**, which already depends on wgpu 29. Cache the answer per device and format tuple. Check the enabled device features, required usage flags and actual pass behavior. Look at the adapter's extra capabilities only if the device enabled them.

```rust
fn can_render_four(
    adapter: &wgpu::Adapter,
    enabled: wgpu::Features,
    color: wgpu::TextureFormat,
    depth: wgpu::TextureFormat,
) -> bool {
    use wgpu::{Features, TextureFormatFeatureFlags as Flags, TextureUsages as Usage};
    let info = |format: wgpu::TextureFormat| {
        if enabled.contains(Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
            adapter.get_texture_format_features(format)
        } else {
            format.guaranteed_format_features(enabled)
        }
    };
    let c = info(color);
    let d = info(depth);
    let uses = Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING;
    c.allowed_usages.contains(uses)
        && d.allowed_usages.contains(uses)
        && c.flags.sample_count_supported(4)
        && d.flags.sample_count_supported(4)
        && c.flags.contains(Flags::MULTISAMPLE_RESOLVE)
}
```

This is a preliminary filter for the color and depth path shown. Confirm blendability, any additional attachments, platform-specific multisampled depth sampling, texture usages for copies and the real pipeline layouts. Initialize conservatively if the renderer is unavailable. The engine must communicate capability information back to the main world before switching the camera. Log fallback reasons once per change. Do not blindly convert arbitrary integers with `Msaa::from_samples`. Bevy 0.19.1 accepts only 1, 2, 4 and 8. Offer 2× or 8× only after the exact backend combinations and custom passes have been qualified.

### How much memory does this imply?

Consider one RGBA8 color attachment and one 32-bit depth attachment. At 1×, model a single working color and depth pair. At 4×, also include one single-sample color resolve. Divide bytes by 1,048,576 for MiB. This simplified calculation excludes additional ping-pong images, swapchain, snapshot, post-processing, HUD, allocation granularity, compression and driver residency.

```rust
fn attachment_bytes(width: u32, height: u32, samples: u32) -> u64 {
    let pixels = u64::from(width) * u64::from(height);
    let resolve = if samples > 1 { 4 } else { 0 };
    pixels * (8 * u64::from(samples) + resolve)
}
```

| View | Scale | Working size | Effective samples | Modeled attachment storage |
|---|---:|---|---:|---:|
| 1080p | 100% | 1920 × 1080 | 1 | 15.8 MiB |
| 1080p | 100% | 1920 × 1080 | 4 | 71.2 MiB |
| 1080p | 125% | 2400 × 1350 | 4 | 111.2 MiB |
| 1080p | 150% | 2880 × 1620 | 4 | 160.2 MiB |
| 1080p | 200% | 3840 × 2160 | 1 | 63.3 MiB |
| 1440p | 100% | 2560 × 1440 | 4 | 126.6 MiB |
| 2160p | 100% | 3840 × 2160 | 4 | 284.8 MiB |

At 1080p and 100%, the modeled delta between 1× and 4× is 55.4 MiB. A 200% target shades four times as many pixels as 100%. With 4× MSAA, covered samples multiply while shader execution depends on the pipeline. Similar attachment storage does not imply similar frame cost. Compare GPU time, bandwidth, actual peak memory and motion quality independently.

## 12. Protect the custom render passes

[T311](../tasks/T311-anti-aliasing-render-passes.md) records a real validation failure when a single-sample lens probe layout received four-sample depth. Refraction also had a color-depth mismatch. A default unattended run with AA off missed both. Make the on-path a permanent test case.

| Pass | Current contract to preserve | Test that exposes a mistake |
|---|---|---|
| [Actor shadows](../../source/visual/src/actor_shadow.rs) | Receiver specialization includes format and sample count. Its separate projection target remains single-sample. The scene receiver uses `get_color_attachment()`. | Shadow across adjacent polygons and a transparent object during movement |
| [Lens probe](../../source/visual/src/lens_probe.rs) | Selects a multisampled or regular depth layout using the actual depth texture. The multisampled shader reads sample 0. | Twilight Town with a sun probe active, including partial occlusion. Stay well past the first few seconds. |
| [Refraction](../../source/visual/src/refraction.rs) | Scene pass matches `msaa.samples()` and uses the view attachment. Sampling a detached single-sample copy avoids reading the active attachment. | Real distortion over moving geometry and particles, plus the synthetic test geometry |
| [Glow](../../source/visual/src/glow.rs) | Operates on resolved scene data and its own one-sample images. Preserve alpha meanings and reset behavior. | Bright silhouettes over dark backgrounds, translucent blends, glow disabled |
| [Focus](../../source/visual/src/focus.rs) and [feedback blur](../../source/main/src/cutscene/blur.rs) | Check resolved inputs and one-sample targets. Recreate or clear histories after size or camera changes. | A focus event, rapid camera cut, Drive transition, minimize and restore |
| HUD and menu pictures | Composite after scene processing at the intended presentation resolution. Preserve the existing gamma-space composition and independent sampling. | Small glyphs, outlines, fine bars and transparent portrait edges at 75%, 100% and 150% |

**Proposed diagnostic guard.** At preparation, include sample count in any key for a pipeline that writes the scene with its depth. At draw, compare the actual attachments. Bind multisampled depth to the matching layout. Keep overlay and post-processing passes that consume resolved images single-sample.

```rust
// Sketch inside a depth-tested custom scene pass.
let samples = msaa.samples();
debug_assert_eq!(depth.texture.sample_count(), samples);
let key = ReceiveKey {
    format: target.main_texture_format(),
    samples,
};
let color = target.get_color_attachment();
// Specialize with key, set MultisampleState.count = key.samples,
// and pass this color attachment alongside the matching depth view.
```

A debug assertion is a development aid. Do capability checks and fallback **before** encoding a bad pass in release builds. Recheck the pass after toggling AA, resizing, changing graphics API, replacing a camera and returning from the world map. A reused bind group must still match the current view, sample type, extent and resource lifetime.

### A better lens edge experiment

Sample 0 can flip as thin geometry crosses a probe site. In an opt-in experiment compare the current probe with the fraction of visible samples. Use the existing visibility test for each sample. Preserve its depth convention and thresholds. An average of raw depth values can describe a surface that is absent.

```wgsl
// Sketch only for the multisampled variant. Keep the current depth predicate.
fn visible_fraction(pixel: vec2<i32>) -> f32 {
    let n = textureNumSamples(scene_depth);
    var total = 0.0;
    for (var i = 0u; i < n; i += 1u) {
        let z = textureLoad(scene_depth, pixel, i32(i));
        total += select(0.0, 1.0, visible_at_depth(z));
    }
    return total / f32(n);
}
```

Compare a static occluder, slow pan and abrupt camera cut. Measure flicker, latency and halo size. Keep sample 0 in the comparison profile. This is a new artistic decision with no established reference tolerance.

### Expand coverage one view at a time

1. Field only first, including mode switches, alternate outfits and prefetch.
2. Trial the world map separately. Measure time to the first complete ship and map. Its startup currently observes a global waiting count.
3. Trial 3D event cameras with focus, fog, feedback blur and cutscene rate changes. Pre-rendered movies and 2D screens gain nothing from scene MSAA.
4. Only then consider isolated model previews. Their small resolution and lower screen area may make a larger target or existing single-sample path preferable. Preserve inspector settings for diagnostic reproduction.

Do not blanket-replace every `Msaa::Off`. The snapshot, history, HUD and diagnostic views have distinct purposes. Avoid enabling a permanent second high-resolution multisampled camera to solve a narrow preview issue.

## 13. Improve texture quality and frame pacing

### Pick the treatment for the visible defect

| What the player sees | First experiment | Evidence to collect |
|---|---|---|
| Stair steps on actor and building silhouettes | Existing 4× MSAA at 100% | Crops and slow pan, GPU p95 and peak attachment storage |
| Road or floor texture shimmers at an angle | Check complete mip chain and effective anisotropy, then trial 8× | Fixed diagonal camera path, distant detail, cache and sampler variants |
| Fine cutout edges sparkle | Inspect alpha thresholds and authored mips. Trial coverage-preserving generated mips on suitable cutouts only. | Thin detail, edge opacity and draw order at several distances |
| HUD text is soft | Check native UI target, pixel alignment and sampler. Exclude HUD from post-AA. | Exact glyph and bar captures at several window and render sizes |
| Image stutters on first use | Record pipeline readiness, texture upload and CPU effect decode separately | Initial appearance, first use after a toggle and a second visit |
| Glow or distortion produces bright fringes | Inspect resolve order, alpha class, linear versus stored color and sampler wrap | Matched background, transparency and glow-on/off captures |

### Improve the existing texture path

[room.rs](../../source/visual/src/room.rs) `map_sampler` already sets anisotropy to 4. `sharp_sampler` supports intentionally nearest-sampled content. `mip_levels` preserves a decoded BC3 chain. The fallback decodes the full-size image and calls `box_mips`, including cases where authored plain-pixel lower levels may be available.

**First quality experiment.** Add a bounded decoder for a verified plain-pixel DDS mip chain in [hd_image.rs](../../source/data/src/hd_image.rs). Reuse the existing layout checks. Validate nonzero dimensions, per-level pitch where applicable, cumulative sizes, declared length, level count, trailing surfaces and channel order. Preserve every authored level that passes. For unsupported layouts retain the existing explicit fallback and log which path was selected. Test odd dimensions, 1 × N and N × 1, a truncated final mip, extra surfaces and alpha-channel preservation.

**Second experiment.** Offer enhanced anisotropy on eligible surfaces. Keep the current reference sampler and per-axis addressing. Do not override deliberately sharp textures, glyph atlases, point-sampled data or sprites.

```rust
// Sketch inside map_sampler, after choosing address modes.
let level = match requested_anisotropy {
    8 if device_allows_8 => 8,
    16 if device_allows_16 => 16,
    _ => 4,
};
sampler.set_anisotropic_filter(level);
```

The pinned Bevy image helper sets minification, magnification and mip filtering to linear. Respect the actual device support. Rebuild or reacquire affected sampler bindings when changing the option. Include the filter and both address modes in any reuse key. Avoid re-decoding the source when only a sampling state changes.

For generated mips, compare the existing byte-space box filter against an optional linear-light reduction for suitable color assets. For transparent cutouts also test premultiplication during reduction and coverage preservation. Converting every texture this way could change hidden RGB, additive effects, masks or the intended gamma response. Keep these enhancements separated from the reference decoder.

### Remove one full copy from the HD map upload

I would start the graphics performance work here. In [room_spawn.rs](../../source/main/src/test_room/room_spawn.rs) around lines 596–606, `spawn_room` borrows the room, clones the full-resolution RGBA buffer, then clones every lower level. In [room.rs](../../source/visual/src/room.rs) around lines 843–868, `mipped_region_image` calls `levels.concat()` to allocate a second full copy for a multi-level upload. The original room still owns its pixels during both copies. On this path a 16 MiB chain can have about 48 MiB of pixel payloads live at once, before any GPU staging. This arithmetic describes one texture during packing. The actual process peak depends on what else is live at that instant.

Keep the borrowed room interface. For an eligible multi-level texture, allocate the destination once and copy each slice directly into its final location. A candidate helper follows, tested in [load_examples.rs](load_examples.rs).

```rust
fn pack_levels(base: &[u8], smaller: &[Vec<u8>]) -> Option<Vec<u8>> {
    let size = smaller.iter().try_fold(base.len(), |n, mip| n.checked_add(mip.len()))?;
    let mut out = Vec::new();
    out.try_reserve_exact(size).ok()?;
    out.extend_from_slice(base);
    for level in smaller {
        out.extend_from_slice(level);
    }
    Some(out)
}
```

Use the same validated input levels and size ceilings. Convert allocation failure to a contextual load error. Extract the existing image descriptor construction into a helper that takes packed bytes and level count. Keep the original owned-vector entry point for other callers until inspected. This avoids changing the cutscene and character texture contracts in the first patch.

```rust
// Sketch for the multi-level branch only. Leave animated environments alone.
let lower = part.hd_mips.get(i).map(Vec::as_slice).unwrap_or_default();
let data = pack_levels(&hd.pixels_rgba, lower).ok_or(UploadError::TooLarge)?;
let count = u32::try_from(lower.len() + 1)?;
let handle = add_packed_map(hd.width, hd.height, count, data, r.wrap, images);
```

The current closure returns a handle. To use `?`, factor preparation into a fallible helper and propagate the error before committing the room. Preserve `Rgba8UnormSrgb`, render-world ownership, mip order, wrap flags and the later sharp-sampler override. Leave the single-level and oversized fallback intact for this comparison. Check exact upload bytes, allocations, CPU packing time and the first visible frame. Later, prepare the contiguous layout on the worker and transfer ownership to the renderer to remove the remaining frame-thread copy.

The same clone pattern occurs in `room_spawn::model_texture` and [cutscene::model_image](../../source/main/src/cutscene.rs). Once the map experiment passes, use an iterator of borrowed pixel slices for all three. In `model_texture`, the cache guard currently spans packing and `images.add`. Check threading and cache ownership before shortening that critical section. Avoid creating duplicate GPU assets if more than one caller can populate the same key.

### Keep smaller authored levels when a texture is oversized

There is a smaller experiment before changing formats. In `mipped_region_image`, an image wider or taller than `texture_limit::max_side()` goes through the same fallback as a single-level image. The function hands level zero to `region_image` and discards the remaining prepared levels. For an eligible complete chain, choose the first level that fits and preserve its remaining levels. Confirm that UVs use normalized coordinates and that the reduced texture needs no dynamic updates or atlas-specific pixel coordinates.

```rust
// Sketch for a validated, nonempty, contiguous mip chain.
fn first_fitting_level(mut w: u32, mut h: u32, levels: usize, side: u32)
    -> Option<(usize, u32, u32)>
{
    for i in 0..levels {
        if w <= side && h <= side { return Some((i, w, h)); }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    None
}
```

For a synthetic 4096 × 2048 chain with a 1024-side limit, choose level 2 at 1024 × 512. If no level fits, keep the current fallback. Use the chosen dimensions and remaining level count in the descriptor. Compare a slow camera pan through the affected surfaces. Check that sharp textures and CPU-updated paths remain unchanged.

### Trial compressed uploads on eligible static maps

`read_bc3_mip_layout` already returns checked offsets, dimensions and encoded lengths. `decode_bc3_mip_chain` expands each level into normalized RGBA. An optional native BC3 upload could reduce CPU decode time and transferred bytes **when a texture can stay compressed for its entire use**.

```rust
// Sketch after source and payload validation, before any RGBA expansion.
if device_has_bc
    && static_texture
    && !requires_cpu_pixels
    && !requires_atlas_repack
    && let Ok(layout) = read_bc3_mip_layout(bytes, declared_length)
{
    return upload_verified_bc3_levels(bytes, &layout, color_policy);
}
decode_and_upload_rgba(bytes, declared_length)
```

Use enabled `TEXTURE_COMPRESSION_BC`, valid block alignment and format usages, the correct unorm or sRGB policy, explicit level offsets and the existing CPU fallback. Skip TEXA writes, CPU recolors, dynamic regions, incompatible texture copies, unsupported dimensions and diagnostic readbacks requiring exact CPU bytes. Confirm the normal path does not first do the entire RGBA decode.

A synthetic 2048² base level has 16 MiB of RGBA8 and 4 MiB of BC3 data at 16 bytes per 4 × 4 block. That is 12 MiB fewer payload bytes for that level, before staging or alignment. A large full mip chain adds roughly one third before small-block rounding. This estimates payload size only. Compare actual allocations and upload bytes. The repository's normalized CPU interpolation is deliberate. A hardware decoder can produce different finite pixel values, so keep this route opt-in until matching is demonstrated.

### Shader startup and the blocking blit

The local pinned Bevy core pipeline's `upscaling::prepare_view_upscaling_pipelines` specializes a `BlitPipelineKey` for the output format, blend state, source compositing space and **one** output sample. On a new key it calls `block_on_render_pipeline`. The field can use 4× internally while this final copy remains one sample. Increasing a compiler thread count already failed to move the historical result reliably.

1. Instrument the wait from process start, renderer initialization, first surface, first extracted target and first completed blit. Record per-backend format and blend key. A wait behind unrelated work is different from slow compilation of the blit itself.
2. After render resources and shaders exist, queue the exact previously observed first-output key early, before optional material variants. Reuse Bevy's existing specialization cache. Never synchronously wait on the game frame thread for speculative variants.
3. Compare the first window, first field and first MSAA toggle independently. If early submission just moves the wait or captures a wrong key, remove it. Avoid a permanent engine fork to change this one call.
4. Track the required IDs for the active view. [pipelines.rs](../../source/visual/src/pipelines.rs) publishes the global waiting count, which [world_map.rs](../../source/main/src/world_map.rs) already combines with settling and a timeout. Unrelated preview work can inflate a global count. A zero count alone also cannot establish that a delayed asset has requested its pipeline.

```rust
// Sketch in the render world. Use the existing blit pipeline resources.
let key = BlitPipelineKey {
    target_format: first_output_format,
    blend_state: first_output_blend,
    samples: 1,
    source_space: first_compositing_space,
};
let id = blits.specialize(&cache, &blit_pipeline, key);
required_for_this_view.push(id);
// On subsequent render frames check readiness and explicit error states.
// Keep the existing safe wait in Bevy until the measured key is ready.
```

Distinguish compiling, ready and failed. Carry the view generation with a readiness message, drop stale answers, and show a diagnostic for failed essential pipelines. A bounded timeout can report a failure or select a tested fallback. It should never mark an incomplete scene as verified. Do not precompile every material for every sample count.

### Post-processing choices

A lightweight spatial AA pass is worth trying on systems where 4× is too costly, applied to the resolved 3D image before UI composition. Compare detail loss on line art. Temporal AA is a later research item because it needs reliable motion information, previous transforms for skinned actors, disocclusion handling and history resets at cuts, teleports, scale changes and scene boundaries. Fast transparent effects and HUD text are particularly sensitive. Keep one stable comparison preset and label any enhanced visual policy separately. No new post-process belongs in default fidelity comparisons without a scope decision.

## 14. Run a controlled comparison

### Build the right executable

`cargo run -p main --locked -- --frames 180` runs the synthetic smoke binary. It does not enter the launcher, validate a game source, prepare a door, or exercise a field camera. Use the explicit `KH2RW` target for performance work. The workspace already has `perf-diag`, `perf-trace`, [perf_report.py](../../tools/perf_report.py), [trace_summary.py](../../tools/trace_summary.py) and the [performance baseline](baseline.md). Older examples mention removed features. Use the current [main manifest](../../source/main/Cargo.toml).

The following PowerShell example is a **future measurement recipe**. Supply a supported, selected root, private manifest, valid field configuration and separate test settings through the four local input variables. Use a fresh PowerShell session. Keep outputs private, ensure the settings are an expendable copy, and run from the repository root. The direct room route isolates field load and excludes the launcher's package sweep.

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
cargo build --release --locked -p main --bin KH2RW --features perf-diag
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }

$inputs = @($SteamRoot, $Manifest, $RoomConfig, $TestSettings)
foreach ($p in $inputs) {
    if (-not $p -or -not (Test-Path -LiteralPath $p)) {
        throw 'Supply all four private input paths'
    }
}
$run = Join-Path $env:LOCALAPPDATA ("KH2FinalRewrite\perf\" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $run -ErrorAction Stop | Out-Null
$env:KH2_LOAD_TIMES = '1'
$env:KH2RW_TRACE = Join-Path $run 'handoff.txt'
$env:KH2RW_SETTINGS_FILE = (Resolve-Path -LiteralPath $TestSettings).Path
$env:KH2RW_READ_AHEAD_LOG = '1'
$env:KH2RW_GPU_ALLOC_REPORT = '1'

$events = Join-Path $run 'events.jsonl'
$perf = Join-Path $run 'perf'
$captures = Join-Path $run 'captures'
$stderr = Join-Path $run 'stages.txt'
& .\target\release\KH2RW.exe room $SteamRoot $Manifest $RoomConfig --log $events `
    --autoplay $captures --frames 1800 --capture-at 1750 --perf $perf 2> $stderr
if ($LASTEXITCODE -ne 0) { throw 'Inspect the private run log' }
python tools/perf_report.py (Join-Path $perf 'frames.csv') $events --ticks 0:1500
```

Confirm the destination and door in the event log. The above window is illustrative. The script's route varies with fixture and build, and a capture during a fade can be invalid. Keep captures out of the timed window. For launch, start the same binary through the normal launcher path, record the host timeline and separately time the sweep, title choice, world-map decision and first field. Do not compare a direct room launch to a launcher run and attribute the difference to one patch.

For a separate diagnostic run build with `--features perf-diag,perf-trace`. Set `TRACE_CHROME` to a unique file under the private run folder **before launching**. Otherwise the trace can land in the working directory. Confirm the features in each build and keep the binaries distinguishable. Replay candidate changes on ordinary release builds too. Detailed traces, allocation counting and screen capture can perturb timing.

### What the switches isolate

| Current control | What to measure |
|---|---|
| `KH2_LOAD_TIMES=1` | Sequential stage deltas on stderr. Add job start/end marks before interpreting a join. |
| `KH2RW_TRACE=<private file>` | Host, handover and part milestones. Distinguish clock sources and request IDs. |
| `KH2RW_PRELOAD=1` for a direct field | Enables in-play preparation paths. It does not run the launcher sweep by itself. |
| `KH2RW_NO_READ_AHEAD=1` | Map speculation disabled, holding other enabled preparation constant |
| `KH2RW_READ_AHEAD_LOG=1` | Handovers, bytes, decode and wait when the relevant path runs. Add explicit miss reasons. |
| `KH2RW_NO_SOUND_WARM=1` | Isolate existing bank warming |
| `KH2RW_NO_CAPTURE_AHEAD=1` | Isolate neighbor capture work |
| `KH2RW_SETTINGS_FILE=<private copy>` | Explicit sample preference, render scale, backend and frame cap in unattended runs |
| `KH2RW_GPU_ALLOC_REPORT=1` with diagnostics | Allocator snapshots. Short-lived upload peaks can fall between snapshots. |

Remove environment variables to return to baseline. A switch checked by presence may still be enabled if assigned `0`. Restart for process-cached environment values. Preserve the user's settings and save files. Keep a no-mod baseline and a fixed, separately documented mod set. Do not reuse a live user save as a disposable test fixture.

### Test matrix and interpretation

| Route | Variants | Primary measurement | Correctness witness |
|---|---|---|---|
| Normal launch | Existing preload off/on, then four independent combinations | Process → first responsive title, total bytes, title → control | Same source decision, menu and accepted input |
| Direct field | Arena, Station Plaza, party room, a large map | Verify, decode, install, first complete frame, first control | Spawn, collision, party, command sheet and first action |
| World-map landing | Correct prediction, changed cursor, stale save/config and hot reload | Useful prefetch rate, canceled work, peak memory | Correct entrance, clocks and progress |
| Same-world doors | First walk, immediate repeat, rapid A → B → A, several exits | Request frame, uncovered wait, install, first 120 ticks | Exact program selection, entities, event order, held button behavior |
| Special handovers | No fade, black/white arrival, event-first, body change, another world | Scene complete, body wait, event start, audio onset | No incorrect frame, missing actor or early movement |
| Effects and battles | HB17, first area enemy, first command, first transformation, first distortion | Main-thread decodes, first-use upload, longest frame | Mission signal, command timing, effect ordering and audio choices |
| Graphics | AA off/on, all six scales, DX12 and Vulkan, Auto, resize, minimize/restore | Actual sample count, shader wait, GPU memory, frame p50/p95/p99 | No validation errors, correct sun, shadow, refraction, glow, focus, HUD |
| Long session | Repeated rooms, menu opens, previews, canceled predictions, Shift+R | Memory plateau, outstanding jobs, retained assets and handles | No old map, sound, portrait, table or preview after invalidation |
| Rejection | Generated invalid indexes, bad chunks, missing packages, wrong epoch and corrupt cache | Time to visible rejection | Unknown or modified input cannot be admitted by a warm cache |

**Method.** Freeze the exact working tree before comparing. Record commit and local diff identity privately, compiler, profile, GPU, driver, actual backend, CPU, storage type, memory, display, scale, sample count, input script, language, selected-source identity and mod state. Do not publish paths or source hashes. Separate file cache, driver cache and in-process cache state. A new process alone is not a cold disk test. Label uncontrolled first launches honestly. Do not purge a user's system cache as a routine benchmark.

For an exploratory screen, alternate baseline and candidate, with at least five comparable warm runs per side. For a decision, target at least 20 paired runs per important route and 100 or more matched transition events for a useful tail view. Report all samples for small groups, medians, paired differences, range and outliers. With too few observations omit p99 rather than implying precision. For many frames from the same run, keep a per-run summary so a single long run does not dominate. Compare A against A first to measure noise.

The existing `frames()` reader starts at the first unpaused row, and its tick window is reconstructed from `fixed_ticks`. It is useful for play. Retain the complete startup trace separately. Log a common request ID, actual simulation tick and monotonic time so paused, held and opening intervals can be aligned. Compare first divergence for scripted inputs, including events, RNG consumption, transforms, animation state, effect triggers and audio starts. Use separate visual comparisons for enhanced modes. Preserve unresolved discrepancies.

### Proposed engineering targets

These proposed thresholds need a specified test PC. They do not establish current performance, gameplay tolerances or a supported hardware floor.

* **Normal launch and field** — look for at least a 15% median improvement in the affected interval and an improvement beyond ordinary A/A variation. Report the absolute milliseconds. A route that already fits the transition benefits more from smoother frames.
* **Warm predicted door** — aim for zero additional wait from map decode on at least 95% of qualifying doors. Track prediction coverage over *all* doors as well so filtering cannot hide misses. Keep authorized presentation timing intact.
* **Active play at a 60 FPS presentation cap** — 16.67 ms is one display interval. Investigate every new frame over 33.3 ms in the first 120 ticks and every frame over 50 ms on the measured route. Keep simulation ticks and presentation timing separate.
* **Memory** — require a stable post-cleanup plateau, bounded speculative jobs and recorded transient peaks. As an initial review threshold flag any unexplained increase above 5% in peak commit or GPU usage versus the same settings. Compare enhanced AA separately.
* **Correctness** — no stale publication, source-validation shortcut, new render validation error, wrong room, missed input, changed event order or unexplained state divergence. Measure performance and fidelity independently.

## 15. Ship in small reversible changes

| Change set | Files to start in | Proof before expanding | Rollback |
|---|---|---|---|
| A · Diagnostics | `load_timer.rs`, `host.rs`, `room_area.rs`, `perf_report.py` | Synthetic timestamp fixtures, inline fallback preserved, missing spans flagged | Disable optional recorder |
| B · Queue correctness | `area/read_ahead.rs`, `mod_files.rs`, `world_landing.rs`, `host.rs` | Replans, wrong session, late completions, failed spawn, reload during prefetch, byte limit | Disable speculative reads and use checked demand reads |
| C · Startup choice | `launcher.rs`, `launcher/install.rs`, `preload.rs`, consumers of `wanted` | Old settings round-trip, skipped sweep, four combinations | Restore legacy effective mode |
| D · Door setup | `area.rs`, `area/loading.rs`, `room_area.rs` | Compare caller frame, worker, adopted state and explicit override fallback | Preserve a tested inline path |
| E · First field | `room_load.rs`, `room_input.rs`, `party_limit.rs`, `party_room/` | One join, identical roster and captures, lower allocation peak | Split roster ownership and scheduling into separate commits |
| F · First ticks | `command_layout.rs`, `sound.rs`, `room_sound.rs`, `effect_draw.rs` | First-use timing with no late or stale content | Disable each speculative product independently |
| G · Working set | `low_cost.rs`, `host.rs`, `room_area.rs` | Controlled memory-pressure and long-frame comparison | Restore existing trim scheduling |
| H · Graphics | `settings.rs`, `settings_room.rs`, `room_spawn.rs`, visual passes | Device query, camera recreation, UI state and complete pass matrix | Single-sample scene, preserved preference |
| I · Advanced experiments | `pipelines.rs`, `room.rs`, `hd_image.rs` | Per-variant timing and paired image comparisons | Current shader and normalized CPU paths |

**Suggested first reviewable change.** Add the request markers and a regression test for two identical `want` calls before worker startup. Fix ownership with the smallest patch that keeps the queued work alive. In the next comparison, measure source-fork cost and skip only the door trim. Keep the menu and renderer changes independent so a visual regression cannot obscure a loading win.

### Run the examples

```powershell
$env:Path = "$HOME\.cargo\bin;$env:Path"
New-Item -ItemType Directory -Path target -Force | Out-Null
rustc --edition 2024 --test -D warnings docs/perf/load_examples.rs -o target/load_examples.exe
if ($LASTEXITCODE -eq 0) { & .\target\load_examples.exe }
```

The eight tests exercise repeated plans, session and mod changes, a late completion, byte limits and retry, queued demand and uniqueness, the AA decision, exposed wait and byte-for-byte mip packing. They deliberately use generated data. They do not create GPU pipelines, model real scheduling or verify installed assets. For production, port the cases to the real modules and add barriers controlling the order in which workers claim and publish. Use deterministic barriers rather than sleeps.

### Source notes and verification boundaries

* [Workspace manifest](../../Cargo.toml), [main](../../source/main/Cargo.toml), [visual](../../source/visual/Cargo.toml), [lockfile](../../Cargo.lock) and [toolchain](../../rust-toolchain.toml) pin the dependencies used for this review.
* I checked the local locked sources for `bevy_render-0.19.1/src/view/mod.rs` (`Msaa` and `ViewTarget`), `bevy_core_pipeline-0.19.1/src/core_3d/mod.rs`, `src/upscaling/mod.rs` and `src/blit/mod.rs`, `bevy_image-0.19.1/src/image.rs`, `wgpu-29.0.4/src/api/adapter.rs` and `wgpu-types-29.0.4/src/texture/format.rs`. Keep those dependency files unchanged. Verify the same symbols again when the lockfile changes.
* The Rust standard library documents [one-time initialization](https://doc.rust-lang.org/std/sync/struct.OnceLock.html), [condition variable waiting](https://doc.rust-lang.org/std/sync/struct.Condvar.html) and [thread handle ownership](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html). Microsoft documents [resident page trimming](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-emptyworkingset) and [page faults](https://learn.microsoft.com/en-us/windows/win32/memory/working-set).
* [Fidelity contract](../fidelity-contract.md), [open questions](../unknowns.md), [project layout](../folder-guide.md) and [prior performance results](results.md) define the scope. Historical results describe their own finite runs. Proposed changes here do not advance gameplay, rendering or performance acceptance.

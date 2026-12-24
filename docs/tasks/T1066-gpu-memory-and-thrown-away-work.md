# T1066 — Less GPU memory and commit, no thrown-away skinning, pictures off the heap once uploaded

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba in the project thread ("look over the entire repo and see if there's anything else we can do to improve performance, less ram"), brief from the project's coordinator. Gate: P30 performance engineering; no gameplay gate moves. Prerequisites: T312, T313, T316, T431, T650, T713. Build: worktree branch `perf/more-savings`, measured on local `main` `0dea111b` and rebased onto `f5d23d4f` (T1070) before the merge (commit ids below are after that rebase), Rust 1.99.0 Windows MSVC, Bevy 0.19.1, wgpu 29.0.4 (Vulkan). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Numbers are in [the results](../perf/results.md#gpu-memory-and-thrown-away-work-t1066). Private evidence (frame records, run logs, captures, Chrome trace, allocator reports, scripts) stays outside the checkout in `%USERPROFILE%\kh2-perf-20261127-out` (`base`, `fb`, `fa`, `fc`, `x*`, `y*`, `ab-*`, `trace-tt`).

## How it was measured

Release `perf-diag` builds, the settings file `KH2RW_SETTINGS_FILE` at 60 FPS, 100% scale, no anti-aliasing, 1920x1080 window. A sampler outside the game read process CPU time, private working set, commit (private bytes) and the `GPU Process Memory` counter once a second; `--perf` gave per-frame busy time (frame minus the cap's sleep), allocations and heap. Scenes: the test room's autoplay (3,600 ticks), Twilight Town (`test-room-tt-01`, Station Plaza with a door, 3,000 ticks), the party battle (`area-tt13-01`, 1,800 ticks), the world map's and the event player's autoplay, the title (1,200 frames) and a room survey of the eight rooms an earlier all-room run found slow. The final figures alternate `main` and the branch, three runs each.

A new perf-diag switch, `KH2RW_GPU_ALLOC_REPORT=1`, logs the GPU allocator's blocks and its largest allocations by label every 600 frames. It showed that the process's commit follows the allocator's *reserved* memory almost one to one (the driver commits system memory for each device block), and that a third of what was reserved held nothing.

## Changes

| Commit | Cause, as measured | Change |
|---|---|---|
| `509f6914` | The driver's memory was never attributed (T313); `--room-survey` panicked on a GPU-only map mesh (since T431) | The allocator report; the survey counts vertices only of meshes kept in main memory |
| `3163e612` | Bevy keeps a 2048² directional (16 MiB) and a 1024² × 6 point-light (24 MiB) shadow map though no light exists (the game draws its own shadows) | `DirectionalLightShadowMap` and `PointLightShadowMap` of size 1 |
| `d4066b3f` | `MemoryHints::MemoryUsage` grows blocks to 64 MiB; after loads 418 of 604 MiB reserved were in use (Twilight Town). The early renderer's fallback used Bevy's speed hints | `MemoryHints::Manual` with 4 to 8 MiB blocks, larger resources get their own; the fallback uses the same settings |
| `2af41ee6` | Animated map objects skinned all their vertices every frame to read the root (`BobAnim::root`); enemies skinned all vertices every tick to read bone matrices (`sample_shapes`) | `evaluated_matrices` (the same evaluation, no skinning); the matrix-count check kept |
| `1e80eb9a` | `keep_weapon_pose` skinned the Keyblade every tick into `weapon_display`, which nothing has read since Skate 3 left (T767) | The system and the field are gone; the FixedUpdate chain keeps its order |
| `97a69760` | The camp menu's four pictures and the door iris kept their pixels after upload (camp ~16 MiB, T313) | Moved to the GPU sheet, as the camp's font and icons already were |
| `c58d03a8` | Every tick measured each effect's quad spread for a log line written only with a log; `present_effects` rebuilt the effect meshes every frame | Spread only when the line is written; meshes rebuilt when `Effects` changed or a target is new |

Tried and dropped: three pipeline-compile threads instead of one (`low_cost::task_pools`), against the 2 s start stall a `perf-trace` run showed in `prepare_view_upscaling_pipelines` (its `block_on_render_pipeline` waits behind every queued pipeline). Start hitches and first frame did not move beyond run-to-run spread.

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p data -p visual -p main --all-targets --locked -- -D warnings` | PASS |
| Tests | NOT RUN by the project's rule (short tests only); no test covers these paths. The proof is the comparison below |
| Release build `perf-diag` | PASS |
| Gameplay event logs, room/battle/Twilight Town, first branch build | FAIL, fixed: the command layout's load and the first mission signal came one tick later in every run. Removing `keep_weapon_pose` had also dropped the `.chain()` that orders read-pad → menus → field; the commit that removes it now keeps the chain |
| Test room, 7 captures × 3 runs, fixed build against `main` | PASS: 2 runs identical at all 7; the third differs where `main`'s own third run differs from its first. Events: only `main`'s own noise kinds (`enemy`, `sound_moved`, `slot_sound_fade`) |
| Party battle, 3 captures × 3 runs | PASS: 8 of 9 identical; one capture differs in 31,670 pixels, and events show only the noise kinds `main` shows between its own runs |
| Twilight Town, 5 captures × 4 runs | PASS for 3 runs: the same 3 captures differ by the same sizes as between two `main` runs, events only sound noise. The fourth (`fc1`) ran while the PC was busy: its area load took 1.6 s instead of 0.5 s, the door opened later and the run went its own way from tick 108. `main` depends on load time in the same way (T313); `fa`, the same code before the order fix, loaded in 0.45 to 0.49 s in all three runs |
| World map, 14 captures, 8 branch runs | PASS by the spread: 4 runs identical to `main` at all 14, the others differ in 1 to 6 captures by a few frames of timing (the ship further along its path); `main` against itself differs in 6 captures in 1 of 6 runs |
| Event player | No verdict: `main` differs from itself in every capture (11 of 11) |
| Title | Not captured (no autoplay); memory and CPU only |

## Uncertainty

- `BobAnim::root` and `sample_shapes` no longer fail when a skinned vertex would be non-finite (the skin step returned an error then); they still fail on a matrix-count mismatch. Shipped data has not produced such a vertex in these runs.
- The PC was 15 to 100% busy with other programs during the runs, so CPU and frame-time differences are within the spread; the memory figures repeat within a few MiB.
- Cold start, the launcher idle on its screen (with saved settings it goes on into the game), Android and Linux were NOT RUN.
- The Twilight Town run that diverged is put down to the PC's load (its area load took three times as long); it was not reproduced on purpose.
- GPU memory read from Windows' counter on an NVIDIA RTX 2070 SUPER only; other drivers may not mirror device blocks into commit.

## Verdict

PASS for the measured work: commit 58 to 172 MiB lower in every scene measured and GPU memory 32 to 257 MiB lower, heap 16 MiB lower in the field, the same pictures and gameplay records as `main`. CPU per frame unchanged within the spread. No gameplay gate moves.

## Next

- Too risky without a listening or play check, left as they are: streaming the ambient sound bank (51 to 58 MiB), the Limit HUD sheets (~48 MiB), the baked enemy clips (23 MiB), music decoded twice in one-track areas (~13 MiB), the working-set trim's 70 to 190 ms stall at start and at doors, main-thread reads at an area's first ticks (capture clips, the tutorial ARD, the first sound decode: 45 to 110 ms each in a trace), pipelined rendering off, mimalloc, bindless materials.
- The blit pipeline's blocking wait at start (`prepare_view_upscaling_pipelines`) is the largest single stall left at a cold start.

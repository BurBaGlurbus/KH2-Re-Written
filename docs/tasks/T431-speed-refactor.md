# T431 — Lighter loads and fewer allocations, with the same game

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba through the project coordinator: "look over the code base and refactor anything that isn't optimal focusing on speed and less resource usage while not degrading quality". Gate: P30 performance engineering; no gameplay gate moves. Prerequisites: T236, T312, T313, T316, T420, T430. Build: branch `perf/speed-refactor` from local `main` `89a6d68` (measured there), rebased onto `b4b6640` to land, package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Numbers are in [the results](../perf/results.md#lighter-loads-t431). Private evidence stays outside the checkout (`%USERPROFILE%\kh2-speed-out`: builds, stack and allocation profiles, `runs\*` captures, logs and samples).

## What was measured first

Release `perf-diag` builds of `89a6d68`, with a private stack sampler, a private allocation counter (allocations by call site over 120 frames, and every allocation of 1 MiB or more) and a private live-heap tracker, in the title, the test room, Station Plaza (the owner's settings capped at 60) and the scripted battle.

- Play at 60 costs about 3.5 ms of CPU a frame across all schedules. The largest parts left are CPU skinning and its mesh uploads (`party_room::present`, Sora's `present`, `bob_present`, `mesh_upload::collect`), which another session is moving to the GPU (#37), and wgpu's command encoding and submission. Nothing else is above 0.25 ms.
- Loading was the clearest waste. One Station Plaza start opened an index 338 times; each open hashed the whole 288 KB index plus a per-chunk digest nobody compared, zeroed a 1 MiB buffer and then read the index a second time to parse it. Package reads hashed 436 1 MiB chunks, but only 182 distinct ones: one chunk of the first package was read and hashed 85 times, by different readers.
- Allocations per frame: Station Plaza 5,300 (about 2.6 MiB), the battle 2,750. Most of these come from skinning and its uploads. Of the rest, effect texture picks built two index lists about 570 times a frame, sprite quads grew a vector one push at a time, Sora's sound, dust and effect triggers deep-copied his whole clip (about 25 lists) three times a tick, and the settings check cloned the settings every frame.
- Memory: map textures and map chunk meshes kept a main-memory copy of what the GPU already has (8.7 MiB of map texels in Station Plaza). The larger items (the area's 51 MiB ambient sound bank, 54 MiB of decoded party-limit HUD sheets, 16 MiB of menu screen sheets) need more than a refactor; see Skipped.
- The frames right after the first one (1.2 s, 0.3 s, 0.7 s in Station Plaza) are mostly the engine's own one-time setup: Vulkan swapchain creation (275 ms), upscaling pipelines (129 ms), first texture uploads (55 ms).

## Changes

| Cause | Change |
|---|---|
| Every index open hashed the index with an unused chunk digest, zeroed 1 MiB, then read the file again | `validation::read_file_whole` reads it once with the same link, file-type and changed-while-read checks. The bytes checked are the bytes parsed. Bytes equal to an earlier open's (which were hashed against the manifest) reuse its parsed records; any other bytes are hashed and parsed as before, so an index changed with the same size and time still fails its open |
| The same package chunk was hashed again by every new reader | Each chunk is still read from its file. When the bytes read equal bytes already checked against the same recorded digest, they are not hashed again (equal bytes have that digest). The shared chunks (at most 24) are let go 2 s after the last chunk read, from the low-cost plugin's per-frame system, so play holds none. Each reader keeps 8 chunks instead of 32 |
| Map textures not written by a TEXA animation, and map chunk meshes, kept main-memory copies | `room::region_image` takes `animated`; only animated images keep their pixels. Map chunks and the hidden F1 collision overlay use `room::static_mesh` (GPU only; their bounds are taken in the frame they are added) |
| `TexKey::pick` collected index lists on every effect draw | Searches the textures in place, last first; a test checks it against the old rule over every mask and pointer |
| `sprite_quads` built a new vector per shape and grew it a push at a time | `emit_sprites` writes into the frame's quad list, reserved once per shape |
| `sora_sounds`, `sora_dust` and `drive_room::motion_effects` cloned Sora's clip every tick | They borrow it |
| `apply_settings` cloned the settings twice every frame to compare them | Compares first, clones only to apply |
| The mixer allocated two buffers on every output callback | Keeps them |
| The run log wrote each JSON record in dozens of unbuffered writes | One write per line, same bytes |
| Menu, talk-snapshot and journal cameras were written every frame | Written only when their active flag changes |

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (after one needless borrow was fixed) |
| `cargo test --locked` | PASS: 1,296 passed, 0 failed, on the branch rebased onto `b4b6640`, with new tests: an index opened again reuses its records only while its bytes match; readers share a checked chunk and a changed file still fails; texture picks without index lists find what the lists found |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS |
| Scripted battle, base against new: six captures (ticks 600 to 3599) | PASS: all identical, as are two runs of the base |
| Scripted battle, gameplay events per tick (timing, memory and shown-pose records left out) | PASS: 680 and 680, identical; two runs of the base are identical in the same way |
| Load CPU, alternating builds, start to 60 frames after the first | Measured: Station Plaza 13.1 to 13.2 s before, 11.1 to 11.2 s after (three pairs); test room 12.6 to 13.6 s before, 10.4 to 11.7 s after (two pairs) |
| Heap after the load (`perf-diag` record, last frame) | Measured: Station Plaza 431 to 419 MiB, battle 364 to 367 MiB, test room 349 to 351 MiB |

## Skipped, and why

- CPU skinning, mesh uploads and the skinned draw path: GPU skinning (#37) is being done by another session.
- Enemy spawns open the library five or six times and decode the same object table, battle table and system file three or four times each (`EnemyCombat::load`, `ScriptBrain::load`, `ScriptFx::open`, `target_params`). The loader sits next to the collision code the moving-collision work is changing. The cheaper index opens and chunk reads above already cut part of this cost.
- The 51 MiB ambient sound bank and the 54 MiB of party-limit HUD sheets stay decoded in main memory. Cutting them means decoding sounds from the package on demand, and HUD draws referring to GPU sheets instead of pixel slices (the canvas fingerprints and samples them on the CPU). Both are larger changes than this pass.
- Bindless materials for `FogExt` and effects (open since T316): the largest remaining render-thread item, but it changes every map and model draw's binding layout.
- Per-tick environment variable reads, the pad rumble request sent each tick (the exe sends its motor state every tick too), and small per-tick clones (`chest::sync_holdings`, `hud_present`): each well under 0.05 ms.
- `soak_tour`'s vertex count of drawn meshes no longer counts map chunks (they have no main-world vertices now). It is a diagnostic field of a tour another session is editing, so it is left as it is.

## Uncertainty

- Other sessions' builds and runs kept the PC 56 to 100% busy during every measurement, so frame times and per-second CPU do not show the small per-frame savings; the load CPU totals and allocation counts are the figures that repeat.
- Captures and events were compared on the scripted battle only; Station Plaza and the test room have no unattended script, and the magic tour's captures are noisy run to run (T430).
- Area changes were not timed separately; they go through the same index and chunk reads.

## Verdict

PASS for cheaper loads (about 2 s less CPU per start in Station Plaza and the test room, first frame about 1 s sooner) with identical captures and gameplay events; steady-state CPU unchanged within the noise.

## Next

Enemy spawn reads (after the moving-collision work lands), the HUD sheets' and ambient bank's main-memory copies, GPU skinning (#37), bindless materials.

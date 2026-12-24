# T430 — A lighter effect renderer, with the same pictures

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba through the project coordinator: redo the effects and particle renderer so the game is lighter, keeping the 1:1 look already matched. Gate: P30 performance engineering; no gameplay gate moves. Prerequisites: T312, T313, T316, T384. Build: branch `fx/light-effects` from local `main` `14c3848` (measured there), rebased onto `81deca4` to land, package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Numbers are in [the results](../perf/results.md#lighter-effect-renderer-t430). Private evidence stays outside the checkout (`%USERPROFILE%\kh2-fx-out`: builds, `runs\*` captures and logs, batch dumps; `%USERPROFILE%\kh2-lowcost-out\fx-*` samples).

## What the effects cost

T384 put effect mesh work at about 0.27 ms a frame in the scripted battle, so the CPU side had little left after T316. Memory had more: every loaded object container kept each of its effect textures' remaster pages decoded, drawn or not, and every page a draw bound was copied again into a main-memory image beside its GPU texture.

## Changes

| Cause | Change |
|---|---|
| Remaster pages held decoded for every effect of every loaded container | `HdPage` keeps the replacement's own bytes (BC3 DDS, a quarter of the texels) and decodes when a draw first binds the page, with the same decoder the load checks it with, so the texels are the same bits. The load still decodes each page once, so a page that does not decode is left out as before |
| Page images kept their texels in main memory after upload | `effect_draw::page_image` and the clear page are `RENDER_WORLD` only: the engine hands the texels to the GPU and drops its copy (no clone at extraction either) |
| Batches were rebuilt in new vectors every tick, models went through a list of per-model batches and a vector per triangle | Presenters keep their batches between ticks (`effect_mesh::clear_batches`: last tick's keep their room, the rest go); model triangles go straight into their batch in the same order; a triangle's corners are an array |
| A reused batch mesh had its attributes replaced every tick | `EffectMeshes::show` rewrites the mesh's vertices in place, on the same tracked upload path as before |
| The world map and cutscene presenters spawned and despawned an entity and mesh per batch every tick | Both use `EffectMeshes`, as the room has since T316 |
| `mesh_upload::write` trusted every write's length | A write longer than its mesh's slice is skipped instead of running into the next mesh. A logging build showed no such write in the magic tour, before or after |
| The census had no figure for effect texture memory | `effects.memory`: remaster page bytes held and their decoded size, page decodes and the longest, page image bytes in main memory and as texels |

## Tried and not kept

A direct path that packed each batch once at present time and handed the bytes to the upload without the `collect` pass. With it, two Blizzard captures in the magic tour differed from the base in most runs. Bisecting found that the base build differs there too in some runs (a logging copy of the base reproduced the same pixels), so the difference is not caused by the path, but the path was dropped rather than claimed equal on that evidence: its saving was a fraction of the 0.1 ms `collect` pass.

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1,278 passed, 0 failed on the branch, and 1,287 after rebasing onto main `81deca4`, with new tests: an encoded page decodes to the texels its load checked; a mesh rewritten in place is the mesh made new; a tick starts with last tick's batches empty |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS |
| Every spell and Drive batch, base against new: a private copy of each build printed each drawn batch's key, vertex count and a checksum of its positions, colours and UVs, over the full magic tour, the scripted battle and the prize tour | PASS: 15,418 (tick, presenter) pairs drawn by both builds, 56,113 batches, all identical. The builds draw some different ticks (two ticks in one frame); none drawn by both differs |
| Captures, base against new: prize tour (8), scripted battle (7), world map autoplay (14) | PASS: all identical |
| Captures, magic tour (180), base against new, two base runs for the noise floor | PASS with noise: 168 of 180 identical; every differing capture also differs between runs of the base, or (Blizzard at ticks 286 and 300) in a logging copy of the base |
| Captures, the event player | NOT USABLE: two runs of the base differ in every capture |
| CPU and memory, base against new | Measured: commit about 24 MiB lower in battle, CPU unchanged within the spread between runs |

## Uncertainty

- Other sessions' builds ran during every measurement; CPU numbers spread by more than any change made here.
- A page is now decoded at its first draw: the longest decode seen was 0.62 ms (41 in the battle run). No hitch was measured, but frame times were not logged.
- The world map and cutscene programs were not measured for CPU; their captures were compared only on the world map.
- The cause of the Blizzard captures' run-to-run difference in both builds is not found.

## Verdict

PASS for lower memory with identical effect batches; no CPU gain.

## Next

The largest CPU items left are the HUD gauge rasterizer (T384) and bindless materials for `FogExt` and effects (T316). Draw calls and GPU time are still not counted.

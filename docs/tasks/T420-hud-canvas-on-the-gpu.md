# T420 — The field HUD canvas is drawn on the GPU

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, asked for by the coordinator for burba's 1.0 "really light" goal: move the HUD gauge's drawing to the GPU, keep it looking and behaving as it does. Gate: development performance; no final gate is inferred. Prerequisites: T384 (the profile that found the cost), T230/T236 (the tiled software canvas). Build identity: branch `t420-hud-gpu` from local `main` at `14c3848`; release `perf-diag` builds with Skate 3 of `14c3848` (before) and of this change (after). Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-hud-out\` (`cmp1\` the picture comparison, `compare.py`, `topng.py`, both builds) and `%USERPROFILE%\kh2-lowcost-out\hud-*` (the timing runs).

## What was found

The "gauge" cost in T384 is the whole field HUD canvas, not only the gauge: Sora's and the party's gauges, the command menu, the Scan gauge, the lock-on reticle, level-up panels, treasure windows, message windows, banners and the debug menu are all `gauge::Draw` lists rasterized by `gauge::Canvas` on the `hud canvas` thread, then uploaded tile by tile into the HUD image that the 2D layer lays over the window.

## Changes

- `visual::hud_canvas` (new) draws the same `Draw` lists on the GPU before the cameras run (a system in the root render schedule, before `camera_driver`):
  - one vertex per quad corner, the software canvas's two triangles per quad (0 1 2, 1 3 2) and its placement (`(x + CANVAS_PAD) * scale`, `y * scale`);
  - masks write depth only (compare always); sprites with a z are drawn where it is greater than the depth (the GS depth trick, the software canvas's `z > depth`); sprites with z 0 are not tested. Each z is an exact depth (`0.5 + z / 2^24`) written from a flat value, so equal z compare equal;
  - texture x vertex colour, colour clamped at 1 and alpha to 0..1, nothing drawn at alpha 0; SEQD blend 0 "over", 1 additive with the larger coverage, 2 subtractive with coverage kept;
  - drawn premultiplied into an RGBA8 target, whose clamps are the software canvas's (additive stops at 1, subtractive at 0), then resolved to straight alpha into the HUD image through a non-sRGB view, so the image holds the same gamma bytes as before and the 2D layer composes it unchanged;
  - each sheet is copied to the GPU the first time it is seen (by the software canvas's fingerprint) and dropped when more than 16 unused sheets are kept, as the old worker did.
- `test_room::hud_present` hands its draws to `HudCanvas::draw` every HUD frame; the worker thread, its busy wait and the tile uploads are gone (`CanvasWorker` and `texel_upload` removed). The settings room's language swap asks the canvas to send its sheets again (`Hud::forget`).
- `gauge::Canvas` stays as the reference: its tests, the `hud_canvas` bench and `KH2RW_HUD_COMPARE`.
- `KH2RW_HUD_COMPARE=<dir>` (`test_room::hud_compare`): from the 120th HUD frame, every 30th, 20 frames at most, the software canvas draws the same frame into `cpu-NNN.rgba` and the GPU image of that frame is read back into `gpu-NNN.rgba`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS (the timing test `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` failed once with the PC at 100% CPU and passed on the rerun) |
| Unit tests on generated data: placement and uvs, batching in order, exact and ordered depths, sheet copies and drops | PASS |
| GPU against software canvas, scripted battle, 12 frames (`cmp1`) | PASS: no pixel differs by more than 2/255 as the screen sees it (colour x alpha, and alpha); 16-20k pixels of ~92-128k drawn differ by 1-2. Large straight-colour differences occur only where alpha is near 0 |
| The GPU HUD by eye (`gpu-005`, battle with a level-up panel) | PASS: gauges, ring fill, party faces, command menu, panel, status line |
| CPU, memory and frame time, scripted battle, before and after | Measured, see below |
| Frame time with no frame cap | NOT RUN: the uncapped runs stayed at 60 |
| A person playing with it | NOT RUN |

## Results

Scripted battle (`scene.ps1 -Scene battle`), release `perf-diag` builds, 20 s samples, two pairs run alternately (before, after, then after, before), other sessions' builds and tours keeping the PC 85 to 100% busy for every run. CPU is of one core; at 60 FPS, 6% of a core is 1 ms a frame.

| | Before (`14c3848`) | After |
|---|---|---|
| Process CPU, pair 1 / pair 2 | 42.0% / 42.5% | 36.5% / 35.9% |
| CPU time per frame at 60 FPS | about 7.0 ms | about 6.0 ms |
| `hud canvas` thread | 8.0% / 8.1% (about 1.3 ms a frame) | none |
| Render thread (unnamed) | 13.7% / 13.0% | 14.9% / 14.6% |
| `main` thread | 13.5% / 15.6% | 14.6% / 15.7% |
| Private working set | 177 / 183 MiB | 128 / 94 MiB |
| Frame time, median / mean | 16.74 / 17.63 ms, 16.69 / 18.49 ms | 16.75 / 18.22 ms, 16.71 / 18.55 ms |

The frame time is the 60 FPS cap's in both builds (the runs asked `--uncapped` stayed at 60 as well), so it does not move; what the change saves is CPU: about 1 ms a frame, the HUD thread's 1.3 ms less about 0.2 ms more on the render thread for the two passes. An earlier pair at 100% busy (both builds at 25 to 31 FPS) showed the same: 27.3% to 20.4%, the HUD thread's 4.7% gone.

## Uncertainty

- Every run shared the PC with other sessions' builds and runs. The CPU split by thread is the firmest number: the HUD's thread is gone and the render thread grew a little.
- Edge pixels differ by up to 2/255: GPU coverage follows the top-left rule where the software canvas drew pixel centres on an edge twice, and the GPU's bilinear weights and 8-bit blending round differently from the software canvas's floats.
- The GPU canvas draws every HUD frame in full; it costs GPU time the software canvas did not (two passes over a 1366x832 target here), not measured.
- Only the scripted battle's HUD was compared; menus seen only in other rooms (shops, Gummi, the camp's HUD use) were not.

## Verdict

PASS for the HUD canvas on the GPU with the same picture within 2/255; the CPU saving is measured on a busy PC.

## Next

Effect draws batched into one buffer per pass (T384's second item).

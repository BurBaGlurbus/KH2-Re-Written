# T449 — GPU heat while standing still: where it goes, and 4× anti-aliasing at 200%

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba in the project thread (the fans spin up and the GPU reaches about 75 °C in the Dark Margin while doing nothing; "not everything needs to be on the gpu"). Gate: frame cost; no final gate is inferred.
Prerequisites: T427 (GPU skinning), T420 (GPU HUD), T433 (one window). Build identity: branch `issue-142-ship` from local `main` at `4095e57` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): runs and `nvidia-smi` samples under `%USERPROFILE%\kh2-issues-out\gpu\` (`base1`, `user1`, `f_*`, `t_*`, `n_user`), the setting variants beside them.

## What was measured

All runs used The World That Never Was test field (`test-room-eh.json`, area 23) unattended in a 1280×720 window behind others, about two minutes each, on an RTX 2070 SUPER. Each line is the average of 1 Hz `nvidia-smi` samples after the load.

| Run | Scene target | GPU | Power | Highest temperature |
| --- | --- | --- | --- | --- |
| Desktop only | — | 15% | 23 W | 51 °C |
| Defaults (100%, no AA, 60 FPS) | 1280×720 | 25% | 32 W | 56 °C |
| The owner's settings (200%, 4× AA, cap 100) | 2560×1440 | 26–35% | 33–47 W | 58–59 °C |
| The same, 100% resolution | 1280×720 | 27% | 25 W | 56 °C |
| The same, anti-aliasing off | 2560×1440 | 38% | 27 W | 57 °C |
| The owner's settings with CPU skinning (`KH2RW_CPU_SKIN=1`) | 2560×1440 | 29% | 42 W | 59 °C |

The power figures vary by about 10 W between identical runs, so only large differences count. GPU skinning makes no measurable difference.

GPU time per pass (Bevy's render diagnostics, the new `KH2RW_GPU_PASSES=1`) with the owner's settings:

| Pass | 4× AA at 200% (before) | Without it (after) |
| --- | --- | --- |
| See-through 3D (map layers, sky, effects) | 1.9–2.1 ms | 1.4 ms |
| Opaque 3D | 0.5–0.7 ms | 0.25 ms |
| 2D (HUD) | 0.26–0.37 ms | 0.19 ms |
| Upscale | 0.19–0.24 ms | 0.19 ms |
| Total | about 3.2 ms | about 2.0 ms |

The see-through pass is the cost. In this area it shades about 27 million pixels a frame at 2560×1440, 7.4 times the screen, from about 400 visible triangles. That's the map's own stacked layers, and it grows with the window size × Resolution² × frame rate. At a 1920×1080 window and 200% it is about 62 million a frame, 100 times a second.

## Changes

- At Resolution 200% the scene no longer adds 4× multisampling. That resolution already gives four samples a pixel, and 4× more quadrupled the shading and memory for no visible change. At 100–150% the setting works as before.
- `KH2RW_GPU_PASSES=1` (`visual::gpu_passes`): every 300 frames, each render pass's GPU time and shader counts on stderr.
- `KH2RW_SETTINGS_FILE=<file>`: an unattended run reads that settings file and keeps its frame cap behind other windows (measuring runs).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` (with the new `four_times_anti_aliasing_stays_off_at_200_percent`) | PASS (32 test binaries, none failed) |
| The owner's settings after the change (`n_user`) | PASS: GPU time about 2.0 ms a frame, from about 3.2 |
| The owner's own window size, focus and 100 FPS | NOT RUN: unattended windows are 1280×720 and behind others |
| Against the installed game | NOT RUN |

## Uncertainty

- The owner's window size isn't known, so the 75 °C isn't reproduced here. The scaling above is arithmetic, not a run.
- A lighter shader for the see-through map layers, or drawing fully covering sky layers in the opaque pass, could cut the main cost further. Neither is built.

## Verdict

PASS for the cause and the 200% change; the owner's own conditions are NOT RUN.

## Next

The see-through pass: measure which map layers cover the screen several times, and whether any can be drawn opaque or with a lighter shader without a visible change.

# T713 — A lighter GPU frame at the owner's settings, same picture

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba: at max settings the GPU reached about 80 °C and the CPU about 90%. Goal: find what
costs most and cut it without changing the picture. Gate: presentation only (no rule changes). Prerequisites:
T449, T707. Build identity: local `main` after `120f691a`, package 0.1.2, release builds with `perf-diag`. Source:
the selected Steam KH2FM build, validated by each run; the install was only read.

Settings measured: burba's `kh2fm-settings.json` copied outside the checkout (Borderless on the 2560x1440 240 Hz
monitor, Resolution 200% so the scene is 5120x2880, Anti-aliasing on, which T449 already skips at 200%, Custom cap
240, Motion Smoothing on). Hardware: RTX 2070 SUPER, i7-9700F (8 cores). Evidence, outside the checkout in
`%USERPROFILE%\kh2-t712-out`: unattended `room` runs of the arena (`test-room-arena-07`) and Twilight Town
(`test-room-tt`), with `KH2RW_GPU_PASSES=1` for GPU timestamps, `nvidia-smi` and process CPU samples each second,
and the `--autoplay` captures.

## Findings

- At 240 FPS the field used under one core (10 to 12% of all eight) and the GPU 35 to 45% at 100 to 140 W. Nothing
  measured came near 90% CPU; where that figure was read is still open.
- The GPU frame is mostly full-screen work at 5120x2880: the 3D scene's opaque pass (0.4 to 1.4 ms), the glow's
  mask, add and alpha reset (about 0.15 ms each), Bevy's copy of the scene into its image (0.15 to 0.25 ms) and
  the 2D composition (0.1 to 0.4 ms). The HUD canvas draws only when the HUD changes (0.09 ms).
- The opaque pass was slow for unlit materials: every room material's pipeline carried Bevy's whole lighting code
  behind a runtime branch an unlit draw never takes. A test build with that branch removed cut the pass by about
  30% with the same captures.
- The glow's alpha reset rewrote every pixel's alpha each frame, glow on or off, only so the copy into the
  camera's image came out opaque.
- CPU per frame is mostly Bevy's own render preparation and the per-frame presenters for motion smoothing
  (`perf-trace`: render app about 3.4 ms, main app about 2.4 ms outside the 60 Hz tick, with tracing overhead).
  Not changed here.

## Change

- `FogExt::unlit` (copied from the base material by `area_fog::material`, kept by the event's fog swap) is the
  material's pipeline key; an unlit material's fog shader is built with `FOG_UNLIT`, which drops the lit side of
  the branch. Unlit draws run the same instructions as before on their path.
- `glow::opaque_output`: a `Glow` camera that is the first to write its target gets a copy that replaces the
  colour and keeps the target's cleared alpha, with that clear's alpha set to 1, so the reset pass is skipped.
  A camera that is not first on its target, or clears nothing, keeps the reset.
- GPU timestamps for the glow passes, the HUD canvas and the refraction pass under `KH2RW_GPU_PASSES`.

## Results

Sum of the GPU passes per frame, mean of the 300-frame averages after the first, two alternating runs each
(the unattended window was held at 60 FPS by presentation behind other windows during these pairs, so per-frame
GPU time is the comparable figure; whole-GPU use and watts included other programs).

| Scene | Before (ms) | After (ms) | Opaque pass before → after (ms) |
| --- | --- | --- | --- |
| Arena field | 1.31, 1.44 | 0.90, 0.86 | 0.46, 0.49 → 0.21, 0.21 |
| Twilight Town | 1.93, 2.02 | 1.68, 1.68 | 0.89, 1.02 → 0.87, 0.81 |

At a held 240 FPS that is about 330 → 210 ms of GPU work a second in the field and 475 → 405 ms in Twilight Town.
The opaque pass alone, forced unlit in a test build, measured 1.05 → 0.73 ms in Twilight Town at the 60 cap.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p visual -p main --all-targets --locked -- -D warnings`, `cargo fmt --all` | PASS |
| Same picture: 60-cap runs (Motion Smoothing off) before/after against two runs of the old build. Arena: 33 of 35 captures identical, the same 2 differ between two old runs. Twilight Town: every capture identical between two old runs is identical after. World map (`wm --all-worlds --autoplay`): 13 of 14 identical, one 24-pixel speck ≤4/255 | PASS |
| Event scenes (the cutscene's glow camera) | NOT RUN |
| 240 FPS power and temperature before/after on burba's own play | NOT RUN (unattended runs were held at 60) |
| Unit tests | NOT RUN: the remaining tests do not cover rendering |

Verdict: PASS for the measured scenes. Uncertainty: GPU clocks moved between runs, so single figures vary by about
15%. Next: where the 90% CPU reading comes from, then the opaque pass's alpha-tested map chunks (no early depth
test) and Bevy's per-frame render preparation.

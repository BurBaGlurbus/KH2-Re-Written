# T384 — The 1.0 performance baseline

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("optimize the game some more (I want it really light), so the effect and particle renderer system will be redone"). Gate: development measurement; no final gate is inferred. Prerequisites: T312, T313, T316. Build identity: `01968ba`, release with Skate 3; a private `perf-diag` profile build of the same tree. Source: the selected Steam KH2FM build; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-lowcost-out\s10-*` (samples, stacks, a HUD tile count run) and `p10-prof-diag.exe`.

## Results

The numbers are in [the results page](../perf/results.md#the-10-baseline-t384).

- The owner's saved settings run Unlimited: 17% of all cores in Station Plaza. Capped at 60 the same settings cost 3.1%, near the Steam game's 2.8% on its own menu. The setting was left as the owner saved it.
- In battle the largest single cost is the HUD gauge's software rasterizer (`gauge::Canvas`), about 1 ms a frame on its own thread. Its tiles change every frame in battle and are seldom found in its cache.
- Effect meshes cost about 0.27 ms a frame in the scripted battle.

## Checks

| Check | Result |
| --- | --- |
| Station Plaza, Unlimited and 60, 20 s each | Measured |
| Scripted battle, 25 s, and its stack profile | Measured |
| A change to the HUD gauge or the effect renderer | NOT RUN: none was made |

## Uncertainty

- Other sessions' work ran on the PC during every run; one run each.
- Frame rates were not logged for these runs.

## Verdict

Measured; no cost was cut in this task.

## Next

Draw the gauge on the GPU with a depth pass for its masks (the largest CPU item, and the HUD tile cache's memory); batch effect draws into one buffer per pass. Each needs the capture comparisons T312 and T316 used before it can land.

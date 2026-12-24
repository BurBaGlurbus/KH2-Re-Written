# T962 — The crowd's frame cost in the rewrite (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T962 |
| **Gate** | none advanced (frame cost measurement) |
| **Owner** | Claude (effects and crowds thread, 2026-11-27) |
| **Prerequisites** | T1000, T1002 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/effects-crowds` (T960/T961 on local main `5a0a5b3d`), release build |

## Question

#186's "Done when" asks for crowds "at a frame cost close to the original's". This record measures the rewrite's side in the usual crowd room.

## Runs

Hollow Bastion crowd (`crowd-hb17.json`, `--crowd-tour`, `KH2RW_TOUR_CROWD_SWEEP=1 KH2RW_TOUR_CROWD_END=900`, 900 frames, `KH2RW_GPU_PASSES=1`): once with the area's enemies (`KH2RW_AREA_ENEMIES=1`, so crowd members become real enemies) and once without. The M_EX760 crowd (648 records) runs in both. There is no switch that removes the crowd itself, so the GPU passes include it in both runs.

| Measure (per frame) | With area enemies | Without |
| --- | --- | --- |
| Crowd step (`crowd_tick` micros), mean / p95 / max | 22 / 41 / 506 µs | 15 / 18 / 96 µs |
| Crowd quads built (`crowd_draw` micros), mean / p95 | 152 / 223 µs | 139 / 222 µs |
| Quads drawn (all depth-writing) | 612-631 | 603-620 |
| GPU transparent 3D pass (all effects, crowd included), frame 600 | 1.10 ms | 0.60 ms |
| GPU opaque 3D pass, frame 600 | 0.83 ms | 0.27 ms |
| Hitches over 50 ms after the first tick | 49 | 8 |

So the crowd itself costs under 0.2 ms of CPU a frame on average, and its quads go into one batch per crowd. The rest of the difference between the two runs is the made enemies (up to 64 actors), not the crowd.

## The original's side

- From T643/T1000's reading of the program 203 draw: under 1000 records the original draws each record through FUN_1404d7ed0 → FUN_1404ae220. With more than 1000, and every group 0xff, it uses the batch path FUN_1404d7b80. The hb17 crowd (648 records) is drawn record by record there. The rewrite builds one mesh, so it never makes more draws than the original.
- The installed game's frame time in this scene was not measured: it needs a save at Hollow Bastion's crowd battle and played input, and no unattended path reaches it.

## Checks

| Check | Result |
| --- | --- |
| Rewrite crowd CPU and GPU cost in hb17, with and without area enemies | PASS (measured, numbers above) |
| Installed game's frame cost in the same scene | BLOCKED (no unattended way to reach it) |
| Cause of the 49 hitches with area enemies | NOT RUN. They line up with made enemies' turns and `pose_jump` lines. Other threads' builds may have run on the PC at the same time |

Run outputs: `%USERPROFILE%\kh2-issues-out\effects-t960\run1.sh`, `hb17-crowd\`, `hb17-none\` with their `.jsonl` and `.out` (GPU passes every 300 frames).

## Uncertainty

- One run each; no run-to-run noise baseline.
- The unattended window size and frame cap differ from a player's settings.

## Verdict

PASS for the rewrite's measurement. The comparison with the original is BLOCKED, so #186's frame-cost condition is not met.

## Next

A hand-played capture of the installed game at hb17's crowd (frame time) if burba wants the comparison. Look into the made enemies' hitches.

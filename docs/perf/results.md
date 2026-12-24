<h1 align="center">Performance: before and after (T236)</h1>

<p align="center">
  <b>What each round of optimization changed, measured on the same PC.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="baseline.md">Baseline</a> ·
  <b>Results</b> ·
  <a href="load_and_render_review.md">Load and render review</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [Field play (ticks 0–1800)](#field-play-ticks-01800)
- [Camp menu phase (tick 1810 on)](#camp-menu-phase-tick-1810-on)
- [With VSync (100 Hz monitor), test room field phase, one run each](#with-vsync-100-hz-monitor-test-room-field-phase-one-run-each)
- [Unchanged](#unchanged)
- [Where the time went](#where-the-time-went)
- [HD textures, memory and loads (T237)](#hd-textures-memory-and-loads-t237)
- [A long session and the slow rooms (T298)](#a-long-session-and-the-slow-rooms-t298)
- [A game that costs little (T312)](#a-game-that-costs-little-t312)
- [Memory after a load, and the Steam game (T313)](#memory-after-a-load-and-the-steam-game-t313)
- [Rendering refactor (T316)](#rendering-refactor-t316)
- [The 1.0 baseline (T384)](#the-10-baseline-t384)
- [The HUD canvas on the GPU (T420)](#the-hud-canvas-on-the-gpu-t420)
- [Lighter effect renderer (T430)](#lighter-effect-renderer-t430)
- [Lighter loads (T431)](#lighter-loads-t431)
- [Enemy spawns (T432)](#enemy-spawns-t432)
- [GPU skinning (T427)](#gpu-skinning-t427)
- [Menu screen changes (T437)](#menu-screen-changes-t437)
- [Readability refactor (T650)](#readability-refactor-t650)
- [Lighter GPU frame (T713)](#lighter-gpu-frame-t713)
- [GPU memory and thrown-away work (T1066)](#gpu-memory-and-thrown-away-work-t1066)
- [Compressed map images, opt-in (T1308)](#compressed-map-images-opt-in-t1308)
- [World map load on several threads (T1320)](#world-map-load-on-several-threads-t1320)
- [More GPU memory for smoothness (T1360)](#more-gpu-memory-for-smoothness-t1360)
- [Whole code base sweep (T1540)](#whole-code-base-sweep-t1540)

</details>

Measured 2026-10-25 on the same PC, scenes, window and settings as [the baseline](baseline.md): i7-9700F, RTX 2070 SUPER, 1280x720 windowed, render scale 100%, MSAA off, VSync off (`--uncapped`) unless noted. Both executables are `--release --features skate3,perf-diag` builds made the same hour: "before" from the baseline commit `16cec02` (an exported copy of that tree), "after" from local `main` at `1b92156`.

The runs alternated before/after, three of each per scene; Roblox was open throughout, so single runs swing (one "after" room run averaged 93 FPS, the next two 207 and 195). The tables give the median of the three runs. Raw frame records stay private in `%USERPROFILE%\kh2-perf-out\fin-*`.

## Field play (ticks 0–1800)

| | Test room before | Test room after | Twilight Town before | Twilight Town after |
|---|---|---|---|---|
| Average FPS | 58.8 | **194.8** | 45.5 | **147.3** |
| 1% low FPS | 26.8 | **45.9** | 14.0 | **53.6** |
| 0.1% low FPS | 8.8 | 16.1 | 7.2 | 16.6 |
| Frame time avg / p50 / p99 (ms) | 17.0 / 16.8 / 24.7 | 5.1 / 3.8 / 12.3 | 22.0 / 20.6 / 44.0 | 6.8 / 5.9 / 12.1 |
| Worst frame (ms) | 113 | 80 | 139 | 94 |
| Frames over 33 ms | 6 | 5 | 37 | 6 |
| Heap allocated per frame | 12.5 MiB | 2.5 MiB | 13.4 MiB | 3.1 MiB |
| Heap allocations per frame | 8,816 | 4,659 | 8,658 | 5,210 |

## Camp menu phase (tick 1810 on)

| | Test room before | after | Twilight Town before | after |
|---|---|---|---|---|
| Average FPS | 67.5 | 254.2 | 62.6 | 191.3 |
| 1% low FPS | 32.2 | 67.9 | 27.7 | 68.9 |
| p99 frame (ms) | 20.2 | 8.6 | 25.2 | 10.1 |

## With VSync (100 Hz monitor), test room field phase, one run each

| | Before | After |
|---|---|---|
| Average FPS | 57.2 | 99.8 (holds the refresh rate) |
| 1% low FPS | 24.8 | 62.7 |
| p99 / worst frame (ms) | 30.2 / 90.6 | 11.6 / 74.9 |

## Unchanged

- Entities (537–617 in the room, 2,206–3,036 in Twilight Town) and process memory (1.8–2.0 GiB and
  1.3–1.7 GiB).
- Start to first frame (room 8.6–9.8 s before, 8.8–9.5 s after; Twilight Town 6.1–7.3 s before,
  5.3–5.4 s after; mostly the required source check) and the area change's background decode
  (2.0–2.4 s both).
- Gameplay: the room's unattended run logs the same gameplay events at 30, 60, 144, 240 FPS and
  unlimited; captures taken at the same tick match the previous build's.

## Where the time went

The software HUD canvas (14–15 ms of a 19–20 ms main-thread frame) now redraws only the 16-pixel tiles
whose triangles changed, on several threads, and uploads only those tiles; the main thread's frame fell
to about 5 ms. The render thread (now about 9 ms in the room and the limit) lost the HUD texture
re-upload and most mesh re-uploads; what remains is the CPU-skinned characters' meshes, which change
once per tick (see the task record's deferred list).

## HD textures, memory and loads (T237)

Measured 2026-10-26 on the same PC, scenes, window and settings, uncapped. "Before" is local `main` at `1b92156` (the end of T236 above), "after" is `8b2985a`, and "no 3D HD" is `8b2985a` with a temporary, uncommitted patch that keeps the models', maps', map objects' and effects' original textures (the HUD's HD images are required by the source check).

Three alternating runs per build and scene; medians unless a range is given. Discord, a browser and other sessions were running; the no-HD batch ran later and was slower across the board, so its frame rates are not compared. Raw records stay private in the output folder outside the checkout (`f2-*`).

| | Test room before | after | no 3D HD | Twilight Town before | after | no 3D HD |
|---|---|---|---|---|---|---|
| Data decoded (ms after start) | 7,039 | 2,870 | — | 4,161 | 2,205 | — |
| First frame (ms after start) | 8,450 | 3,525 | — | 5,342 | 2,903 | — |
| Door change, background decode (ms) | — | — | — | 2,150 | 777 | 829 |
| Process memory, peak (GiB) | 1.92–2.08 | 1.39–1.57 | 1.43–1.46 | 1.61–1.63 | 1.24–1.27 | 1.28–1.29 |
| Field play FPS (ticks 0–1800) | 221.7 | 205.5 | (171) | 147.1 | 157.4 | (131) |
| Field 1% low / p99 (FPS / ms) | 91.9 / 9.9 | 87.1 / 10.6 | | 59.4 / 12.6 | 62.4 / 11.7 | |
| Camp menu FPS | 282.0 | 259.4 | (234) | 195.6 | 195.0 | |

- Start: the room's data decodes in 2.9 s instead of 7.0 s and the first frame shows at 3.5 s instead of
  8.5 s; Twilight Town 2.2 s and 2.9 s instead of 4.2 s and 5.3 s. The GPU device is now created during
  the decode; most other stages overlap on threads.
- A door change in Twilight Town decodes in 0.78 s instead of 2.15 s, so the screen holds black for less
  time.
- Memory: 0.4–0.5 GiB less at peak. The HD textures add no measurable process memory (uploaded once,
  kept only on the GPU; GPU memory not measured).
- Frame rate: unchanged within noise; the HD textures did not measurably slow drawing.

## A long session and the slow rooms (T298)

Measured 2026-10-30 on the same PC with other sessions' compilers running, so frame times swing about 2x between runs. "Before" is
`f69c1b4` with only the census added; "after" the same tree with [T298](../tasks/T298-session-cleanup-and-map-merge.md). Raw records
stay private in the output folder outside the checkout (`b-*`, `a-*`).

| | Before | After |
|---|---|---|
| Scripted duel, 5 min: running effects at the end, host / joiner | 121 / 99 | 0 / 0 |
| Walk through all 278 rooms: effect containers kept | 212 | 2 |
| Walk: heap, first to last sixth (MiB) | 1,407 to 1,485 | 1,386 to 1,397 |
| Rooms over 50 ms median, of 276 | 81 | 21 |
| Median room: frame (ms), meshes drawn | 39.7, 1,285 | 26.4, 303 |
| lm09, hb34, eh22 (ms, three alternating runs) | 196, 157, 145 | 31, 32, 31 |

The worst rooms were rewriting one material per UV-scrolled chunk every tick, allocating 30 to 80 MiB a frame. The room's five-minute
soak with no duel or doors was already flat in both.

## A game that costs little (T312)

Measured 2026-10-31 on the same PC, one 1920x1080 monitor at 100 Hz, with other programs running (system CPU 35 to 70% busy overall). Release builds with Skate 3; "before" is the owner's release executable and a `perf-diag` build of `804e6a3`, "after" is `9ec10aa`. CPU is the share of all 8 cores over 30 s; memory is the private working set (Task Manager's Memory column), the working set, and private bytes. Frame rates come from `perf-diag` builds of the same code. One run each unless noted. Raw records stay private in the output folder outside the checkout (`f-*`).

| Scene | | CPU, all cores | Memory: private working set / working set / private (MiB) | FPS | p99 frame (ms) |
|---|---|---|---|---|---|
| Title screen | before (V-Sync) | 6.5% | 316 / 418 / 617 | not counted | |
| | after (60 FPS) | 1.8% | 307 / 420 / 549 | not counted (limit 60) | |
| Launcher, idle on its screen | before | 6.1% | 214 / 304 / 510 | not counted | |
| | after | 1.6% | 208 / 298 / 488 | not counted (limit 60) | |
| Station Plaza, the owner's settings (200% scale, anti-aliasing) | before (Unlimited, as saved) | 35.8% | 1,663 / 1,746 / 2,546 | 192 | 9.6 |
| | after (moved to 60 once) | 5.5% | 779 / 890 / 1,348 | 58.4 (60 once warm) | 17.3 |
| Station Plaza, 100% scale, no anti-aliasing | before (V-Sync) | 27.6% | 1,658 / 1,749 / 2,301 | 100 (not counted) | |
| | after (60 FPS) | 6.2% | 754 / 845 / 1,128 | 60 | 17.3 |
| | after, Unlimited (`--uncapped`) | 19.5% | 738 / 820 / 1,099 | 361.5 | 4.5 |
| Scripted battle (test room, Shadow, spells, a Drive form) | before, Unlimited (`--uncapped`) | 12.2% | 1,402 / 1,448 / 1,979 | 59.9 | 19.9 |
| | before (V-Sync) | 12.4% | 1,412 / 1,481 / 2,017 | | |
| | after (60 FPS) | 5.0% | 668 / 730 / 1,009 | 60.0 | 17.2 |

The scripted battle's "Unlimited" is held near 60 by its unattended run's own pacing, as T298 noted.

| Station Plaza, standing, 60 FPS, 100% scale, after five minutes | Before (the old build, capped at 60) | After |
|---|---|---|
| CPU, all cores | 23.5% | 6.2% |
| Average FPS over the run | 51.6 | 59.8 |
| p99 frame (ms) | 48.5 | 17.4 |
| Effect parts running | 205 | 9 |
| Allocated per frame | 112.7 MiB | 3.9 MiB |

- Heap in Station Plaza: 1,378 MiB before, about 540 MiB after, flat over the soak (565 to 590 MiB with the HUD's tiles).
- Start to first frame: 3.0 to 3.4 s before, 3.5 s after.
- Task Manager reads its CPU column the same way as the table; the owner's "about 40%" and 250 FPS match the first Station Plaza row.

Where the rest goes is in [the task record](../tasks/T312-low-cost.md).

## Memory after a load, and the Steam game (T313)

Measured 2026-10-31 on the same PC, other programs running (system about 30% busy). "Before" is `4b197aa`, "after" is `28eb6a1`, both release builds with Skate 3 at 60 FPS. Memory in MiB: Task Manager's Memory column (private working set), then commit (private bytes), then GPU dedicated. CPU is the share of all 8 cores over 15 s. One run each.

| Scene | | CPU | Task Manager | Commit | GPU dedicated |
|---|---|---|---|---|---|
| The Steam game, its KH2 menu, 1280x720 window | first 20 s, then the next 30 s | 2.8%, 1.3% | 525 | 1,293 | 727 |
| This game's title, 30 s | before | 1.7% | 289 | 532 | 203 |
| | after | 1.2% | 111 | 532 | 203 |
| Launcher, idle, 15 s | before | 1.7% | 226 | 508 | 243 |
| | after | 1.7% | 53 | 523 | 243 |
| Station Plaza, 100% scale, no anti-aliasing, 150 s | before | 5.7% | 757 | 1,139 | 333 |
| | after | 5.9% | 221 (176 and 190 at 150 and 480 s in a second run) | 1,143 | 333 |
| Station Plaza, the owner's settings (200%, anti-aliasing), 150 s | before | 5.8% | 771 | 1,348 | 526 |
| | after | 5.8% | 190 | 1,325 | 526 |
| Scripted battle, 35 s | before | 3.4% | 649 | 1,027 | 336 |
| | after | 3.4% | 252 | 1,068 | 336 |

The Steam game's field was not measured, so no row compares play with play. The owner's settings in fullscreen and borderless commit 1,660 and 1,760 MiB.

With area changes (50 s of spells and 3 changes), the working set was 121 to 313 MiB and back to 101 to 121 after each change, where the build before stayed at 804 to 1,040.

The launcher is the practical floor for this engine on this driver: a window and a menu with commit about 500 MiB and GPU about 240 MiB. Task Manager's number is low only until pages are touched again. The Windows trim does not free commit.

## Rendering refactor (T316)

Measured 2026-10-31 on the same PC, other programs running (system about 30% busy). "Before" is `d905230`, "after" is the change, both release builds with Skate 3 at 60 FPS. Two runs each, CPU over 20 s; memory in MiB at the last reading of the run (90 s, 60 s, 25 s, 30 s by row). Frame times are one run each of a `perf-diag` build.

| Scene | | CPU, all cores | Task Manager | Commit | GPU dedicated | FPS | p99 frame (ms) |
|---|---|---|---|---|---|---|---|
| Station Plaza, the owner's settings | before | 5.9%, 5.8% | 189, 210 | 1,326, 1,346 | 526 | 58.4 | 17.14 |
| | after | 4.7%, 4.5% | 181, 184 | 1,328, 1,314 | 526 | 58.5 | 17.14 |
| Station Plaza, 100% scale, no anti-aliasing | before | 6.2%, 6.0% | 170, 171 | 1,122, 1,125 | 334 | | |
| | after | 4.9%, 4.9% | 156, 162 | 1,098, 1,111 | 332, 338 | | |
| Scripted battle | before | 4.5%, 4.4% | 164, 165 | 991 | 334 | 59.7 | 17.73 |
| | after | 4.0%, 3.7% | 160 | 984, 982 | 334 | 59.7 | 17.75 |
| Title | before | 1.8%, 1.2% | 111 | 548, 531 | 203 | | |
| | after | 1.8%, 1.2% | 111 | 548, 533 | 203 | | |

The FPS figures include the start's load. Draw calls were not counted. What each change moved is in [the task record](../tasks/T316-render-cost.md).

## The 1.0 baseline (T384)

Measured 2026-11-06 on the same PC, other sessions' builds and runs on it (system 11 to 31% busy). Release build of `01968ba` with Skate 3. CPU is the share of all 8 cores; memory in MiB is Task Manager's Memory column (private working set), then commit (private bytes). One run each.

| Scene | Frame rate | CPU, all cores | Task Manager | Commit |
|---|---|---|---|---|
| Station Plaza, the owner's settings file (200% scale, anti-aliasing) | Unlimited, as saved | 17.0% | 231 | 1,268 |
| Station Plaza, the same with the cap at 60 | 60 | 3.1% | 141 | 1,264 |
| Scripted battle | 60 | 4.1% | 168 | 978 |

A stack profile of the scripted battle (20 s, a `perf-diag` build) puts the HUD gauge's software rasterizer first: about 1.0 ms a frame on its own thread (7 to 8% of one core), redrawing 14 to 114 of its 4,472 tiles a frame, with 15% of them found in the drawn-tile cache. Effect mesh writes and uploads come to about 0.27 ms, skinning 0.14 ms. Nothing was changed for these numbers.

## The HUD canvas on the GPU (T420)

Measured 2026-11-06, the scripted battle at 60, release `perf-diag` builds of `14c3848` and of T420, two alternating pairs, other sessions' work keeping the PC 85 to 100% busy. CPU is of one core.

| Build | Process CPU | `hud canvas` thread | Render thread | Private working set | Frame time, median |
|---|---|---|---|---|---|
| Before | 42.0%, 42.5% | 8.0%, 8.1% | 13.7%, 13.0% | 177, 183 MiB | 16.74, 16.69 ms |
| After | 36.5%, 35.9% | none | 14.9%, 14.6% | 128, 94 MiB | 16.75, 16.71 ms |

About 1 ms of CPU a frame is saved; the frame time stays at the cap.
## Lighter effect renderer (T430)

Measured 2026-11-06 on the same PC with other sessions' builds running (system 12 to 74% busy). Release builds with Skate 3: before is `14c3848`, after is the T430 change. CPU is the share of all 8 cores; memory in MiB, Task Manager's Memory column (private working set), then commit (private bytes, the average over the sample). Scripted battle 4 runs each, alternating; Station Plaza capped at 60, one run each.

| Scene | | CPU, all cores | Task Manager | Commit |
|---|---|---|---|---|
| Scripted battle | before | 3.5%, 3.6%, 4.5%, 3.7% | 215, 203, 203, 203 | 1,015, 1,012, 1,011, 1,014 |
| | after | 3.9%, 3.8%, 3.2%, 4.1% | 206, 193, 196, 194 | 995, 988, 992, 980 |
| Station Plaza at 60 | before | 3.6% | 143 | 1,267 |
| | after | 3.6% | 140 | 1,270 |

In battle commit falls by about 24 MiB and Task Manager by about 9 MiB. The census accounts for it: the loaded containers' remaster pages took 21.6 MB decoded and now 5.6 MB encoded, and the page images' main-memory copies (4.1 to 4.7 MB) are gone. CPU did not move beyond the spread between runs. Station Plaza has no effects running and does not change.

## Lighter loads (T431)

Measured 2026-11-06 on the same PC with other sessions' builds and runs on it (system 56 to 100% busy). Release `perf-diag` builds with Skate 3: before is `89a6d68`, after is the T431 change on it. Load CPU is the process's whole CPU time from start until it exits 60 frames after its first frame, with the frame rate capped at 60; the builds alternated.

| Scene | | Load CPU (s) | Decoded (s) | First frame (s) |
|---|---|---|---|---|
| Station Plaza, the owner's settings | before | 13.1, 13.1, 13.2 | 4.3, 4.6, 3.9 | 5.6, 5.9, 4.9 |
| | after | 11.2, 11.1, 11.1 | 2.9, 2.9, 2.8 | 4.2, 4.1, 3.9 |
| Test room | before | 13.6, 12.6 | 3.1, 2.6 | 4.2, 3.3 |
| | after | 11.7, 10.4 | 2.4, 2.0 | 3.1, 2.5 |

| Play, one run each | | Allocations per frame | Allocated per frame | Heap after the load |
|---|---|---|---|---|
| Station Plaza at 60 | before | 5,315 | 2.58 MiB | 431 MiB |
| | after | 4,518 | 2.41 MiB | 419 MiB |
| Scripted battle | before | 2,752 | 1.53 MiB | 364 MiB |
| | after | 2,674 | 1.48 MiB | 367 MiB |

A Station Plaza start opened an index 338 times and hashed 436 package chunks, 182 of them distinct; now an index's bytes are hashed once and a chunk already checked is compared instead of hashed again. Frame times and per-second CPU in play did not move beyond the spread between runs. What each change does is in [the task record](../tasks/T431-speed-refactor.md).

## Enemy spawns (T432)

Measured 2026-11-06, release `perf-diag` builds of `b4b6640` (before) and of T432 (after), one run each, the unattended enemy tour (`KH2RW_AREA_ENEMIES=1`, 1,800 ticks at 60) on two Hollow Bastion areas, other sessions' builds running. A spike is a frame over twice the median (16.7 ms); frames at the tour's screenshots are left out; a spawn window is one tick before a spawn to 12 after.

| Area | Build | Worst frame at a spawn | Spikes at spawns | Worst frame in the run | Frames over 33 ms |
|---|---|---|---|---|---|
| hb08 (7 group spawns) | before | 1,575 ms | 29 | 1,575 ms | 21 |
| | after | 18.8 ms | 0 | 30.0 ms | 0 |
| hb20 (4 standing, 5 group spawns) | before | 3,925 ms | 6 | 3,925 ms | 12 |
| | after | 21.8 ms | 0 | 27.5 ms | 0 |

Each enemy had been read and decoded on its spawn frame (about 0.25 s an enemy, most of it in index opens and clip building). The area's fighters are now read ahead with the area; see [T432](../tasks/T432-enemy-spawns-without-a-pause.md).

## GPU skinning (T427)

Measured 2026-11-06, release builds of T427, the unattended battle tour in the tt13 sandbox (Sora, Donald, Goofy and the Heartless, 900 ticks at 60), `KH2RW_NO_POSE_LOG=1`, with GPU skinning on and with `KH2RW_CPU_SKIN=1`, two runs each, other programs running.

| Skinning | Process CPU time | Meshes modified per frame | Allocations per frame | Allocated per frame |
|---|---|---|---|---|
| CPU | 33.2 s, 31.9 s | 114.1 | 8,169 | 3.66 MiB |
| GPU | 29.2 s, 29.4 s | 1.3 | 5,366 | 2.01 MiB |

The unattended run keeps to real time, so frame times stayed at 60 FPS either way; the saving shows as CPU time, about a tenth of it here. See [T427](../tasks/T427-gpu-skinning.md).

## Menu screen changes (T437)

Measured 2026-11-07, release builds of `53fb83e` (before) and of T437 (after), one run each, the room's unattended camp script (5,300 ticks at 60, `KH2RW_MENU_TIMING=1`). A hop is from the frame a screen starts closing to the frame the next one's entry runs.

| Hop | Before | After |
|---|---|---|
| Top level → any screen | 9 frames (150 ms) | 9 frames (150 ms) |
| Any hop that closes the info panel (Abilities list, Items ↔ Abilities, Items → Equip, Customize list, Status pages, back to the top level) | 62 frames (about 1.05 s) | 9 frames (150 ms) |
| Pick lists and popups | 9 frames | 9 frames |

The panel's close group carries a loop end past its 7-frame fade, which the layout player had taken as the group's length; the executable only lets a loop end shorten a group. See [T437](../tasks/T437-menu-screens-without-a-wait.md).

## Readability refactor (T650)

Measured 2026-11-12, release `perf-diag` builds with Skate 3: base is `f13e3443` with only the perf-record fix applied, head is `7fbe8938` (the scripted file splits). The test room's unattended autoplay (arena config 07, 9,400 ticks at the 60 FPS cap), one quiet run each; the two base runs without a frame record are `f13e3443` itself.

| Run | Process CPU (s) | First frame (ms) | Allocations per frame | Allocated per frame | Meshes modified per frame |
|---|---|---|---|---|---|
| base, no record (two runs) | 55.5, 56.2 | 2,276, 2,240 | | | |
| base | 61.0 | 2,411 | 2,741 | 1.26 MiB | 10.5 |
| head | 57.8 | 2,321 | 2,740 | 1.26 MiB | 10.3 |

### The whole-code-base pass

Final figures, 2026-11-13: `main` `d3937e2d` (with the perf-record patch) against the branch head, alternating, three runs per mode (five for the launcher), median and range; allocations a frame after the first 120 frames.

| Mode | Allocations / frame | MiB / frame | Process CPU (s), median (range) |
|---|---|---|---|
| Launcher (process start → first frame) | | | 1,102 ms (1,011–3,532) → 1,008 ms (988–1,453) |
| Title | 891 → 888 | 0.96 → 0.97 | 9.4 (9.4–11.3) → 10.2 (9.9–11.8) |
| World map | 11,580–12,535 → 3,843–4,024 | 9.1–9.8 → 2.4–2.5 | 23.3 (22.9–27.8) → 19.5 (18.8–20.9) |
| Party battle | 5,964–6,000 → 4,226–4,390 | 3.6 → 2.7–3.0 | 31.4 (30.5–33.1) → 29.6 (27.1–31.0) |
| Test room autoplay | 2,792 → 2,472 | 1.60 → 1.29 | 62.6 (59.0–66.9) → 71.9 (64.1–74.1), run-to-run spread (GPU and CPU skinning on the head: 63.8–72.5 and 61.1–74.0) |
| Twilight Town tour | 3,178–3,224 → 2,860–2,902 | 1.77 → 1.42–1.48 | 80.5 (73.0–81.3) → 80.4 (68.4–82.7); heap peak 600–631 → 520–542 MiB |

Only the world map's CPU change stands above the spread. A cold start was not measured (it needs an administrator's file-cache purge).

Moved code costs the same. A `perf-trace` run puts the rewrite's own systems under 1 ms of a frame (mesh uploads 0.18 ms, the party's `present` 0.17 ms, Sora's `present` 0.13 ms); the main thread is busy about 3.1 ms and the render app about 3.8 ms, almost all of it Bevy's pipeline. See [the task record](../tasks/T650-readability-refactor.md).

## Lighter GPU frame (T713)

Measured 2026-11-14 on burba's settings (2560x1440 Borderless, Resolution 200% so a 5120x2880 scene, cap 240,
Motion Smoothing on; RTX 2070 SUPER), release `perf-diag` builds of `120f691a` with GPU timers added (before) and
T713 (after), two alternating unattended runs each, `KH2RW_GPU_PASSES=1`. Sum of the GPU passes per frame:

| Scene | Before (ms) | After (ms) | Opaque pass (ms) |
|---|---|---|---|
| Arena field | 1.31, 1.44 | 0.90, 0.86 | 0.46, 0.49 → 0.21, 0.21 |
| Twilight Town | 1.93, 2.02 | 1.68, 1.68 | 0.89, 1.02 → 0.87, 0.81 |

The glow's alpha reset (0.14 to 0.28 ms) is gone, and unlit room materials skip Bevy's lighting code. At 240 FPS
the field used under one core before and after. Captures match within the run-to-run noise of the old build.
See [the task record](../tasks/T713-lighter-gpu-frame.md).

## GPU memory and thrown-away work (T1066)

Measured 2026-11-27, release `perf-diag` builds of `main` `0dea111b` (before) and of T1066 on it (after), 1920x1080 window, 100% scale, no anti-aliasing, the 60 FPS cap (settings file), alternating, three runs each, medians. CPU is the share of all 8 cores over the run; memory in MiB: commit (private bytes, the median of the run's once-a-second readings), the GPU Process Memory counter's peak, and the heap at the end. The PC was 15 to 100% busy with other programs, so CPU moves within the spread.

| Scene | Commit before → after | GPU memory before → after | Heap before → after | CPU before → after |
|---|---|---|---|---|
| Test room autoplay | 1,406 → 1,258 | 912 → 655 | 572 → 556 | 7.2% → 6.4% |
| Twilight Town (Station Plaza, one door) | 1,570 → 1,398 | 780 → 591 | 643 → 626 | 8.4% → 8.0% |
| Party battle (tt13) | 1,623 → 1,460 | 714 → 580 | 698 → 681 | 11.3% → 11.1% |
| World map autoplay | 1,811 → 1,717 | 761 → 691 | 775 → 775 | 9.9% → 9.6% |
| Event player autoplay | 791 → 704 | 273 → 195 | 304 → 303 | 8.0% → 8.0% |
| Title | 725 → 667 | 339 → 307 | 171 → 172 | 4.8% → 4.8% |
| Survey of the eight slow rooms (one run) | 1,801 → 1,631 | 1,051 → 965 | 667 → 649 | 17.2% → 17.2% |

- Most of the commit a field scene holds beyond the heap is the GPU driver's mirror of the GPU allocator's blocks. Before, the allocator reserved up to 64 MiB a block and a third of what it reserved held nothing after a load (Twilight Town: 418 MiB in use, 604 reserved); with 4 to 8 MiB blocks it reserves 430 to 475 MiB there. The unused Bevy shadow maps were 40 MiB more.
- The eight rooms an earlier all-room run found over 50 ms a frame (ca01, ca14, he01, hb24, hb26, hb27, nm00, tt37) all hold 60 FPS (median 16.67 ms) on `main` already, after GPU skinning.
- Frame busy time, allocations a frame and hitches stay within the spread. A `perf-trace` run of Twilight Town puts the largest stalls left at the start (a 2 s blocking wait for the blit pipeline behind the queued pipelines, window surfaces), the working-set trim (70 to 190 ms), and first-tick reads in an area (capture clips, the tutorial's ARD, a first sound decode); see [the task record](../tasks/T1066-gpu-memory-and-thrown-away-work.md).

## Compressed map images, opt-in (T1308)

Measured 2026-12-15, release builds of `main` `419b21d4` and of T1308 on it with a timing line round `room::hd_textures` (not committed), 2560x1440, 60 FPS cap, two alternating runs each with `KH2RW_BC3_MAPS` unset and `=1`, each area's map then sky. Decode CPU is the work summed over the threads; wall is the step's own time.

| Area | Decode CPU off → on (ms) | Step wall off → on (ms) | RGBA kept off → on (MiB) | BC3 kept on (MiB) |
|---|---|---|---|---|
| Hollow Bastion (hb01) | 227, 233 → 33, 33 | 39, 44 → 7.5, 8.4 | 112.5 → 0.8 | 27.9 |
| Pride Lands (lk05) | 253, 263 → 74, 72 | 64, 58 → 35, 33 | 119.0 → 11.7 | 26.8 |
| Twilight Town (tt05) | 142, 140 → 49, 48 | 31, 31 → 18, 18 | 51.6 → 9.7 | 10.5 |

The GPU holds those images at a quarter of the size (Hollow Bastion's process GPU peak 629 → 533 MiB). Whole-load time and process CPU do not show the saving through the run-to-run spread. With it on, texels differ from the CPU decode by at most 2 of 255 on the scenery; off, the picture is the same as `419b21d4`'s to the pixel. See [the task record](../tasks/T1308-bc3-map-upload.md).

## World map load on several threads (T1320)

Measured 2026-12-15, release builds with `perf-diag` of `main` `e3889a76` and of T1320 on it, with the measuring timers only (not committed), 2560x1440, 60 FPS cap, plain settings, two runs each with `KH2_LOAD_TIMES=1`. The map objects are decoded on several threads and the landing widgets' models read ahead on several threads.

| World map stage | Before (ms) | After (ms) |
|---|---|---|
| Map objects (BOB decode) | 1260, 1300 | 361, 382 |
| Landing and scenes | 796, 793 | 323, 298 |
| Decoded | 3470, 3377 | 1877, 2058 |
| First frame after the hand-over | 3692, 3594 | 2170, 2362 |

All 14 world map captures and the room captures checked (hb01, tt05, tt06) are the same to the pixel. Frames were not changed: at the 60 FPS cap the main thread works 3 to 4 ms and the render thread 4.7 to 5.9 ms of 16.7. See [the task record](../tasks/T1320-world-map-parallel-load.md), which also lists the experiments dropped and the GPU-block finding held for the owner.

## More GPU memory for smoothness (T1360)

Measured 2026-12-15, release builds with `perf-diag` of `main` `02e0d2af` and of T1360 on it, 2560x1440, 60 FPS cap, plain settings, `KH2RW_PRELOAD=1`, the six-door Twilight Town soak, two runs each. GPU blocks are 8 to 32 MiB, and the maps read ahead have their pictures put on the GPU before the door.

| Door soak | Before | After |
|---|---|---|
| Room spawn at a door read ahead | 16-47 ms | 7-12 ms |
| Door frames after the first (8 longest) | 86-121 ms | 62-94 ms |
| Time lost to late frames | 1372, 1762 ms | 1106, 1201 ms |
| Process GPU memory peak | 780, 788 MiB | 965, 989 MiB |

Pictures after the doors are the same to the pixel. With every core loaded, a battle's frames over 50 ms fell from 41 and 38 to 31 and 26 with the larger blocks (T1320). See [the task record](../tasks/T1360-gpu-memory-for-smoothness.md).

## Whole code base sweep (T1540)

Measured 2026-12-23, release builds with `perf-diag` of `main` `86e22c3c` and of T1540 on it, 60 FPS cap, the PC shared with other work, so the figure is the whole process's CPU time for the same work.

| Scene | Before (s) | After (s) |
|---|---|---|
| Story scene, autoplay | 31.33, 34.20, 33.95 | 22.22, 25.34, 30.77 |
| Hunny Slider, 2400 frames | 54.05, 50.61 | 42.17, 42.22 |
| Load of a Twilight Town room (tt06) | 19.38, 19.09, 18.70 | 16.94, 16.38, 16.33 |
| Mulan crowd battle (mu07), 1500 frames | 41.91, 43.08 | 40.80, 37.86 |

The room echo in silence fell from 36.25 to 0.28 ms for each second of sound, with the same samples. See [the task record](../tasks/T1540-performance-sweep.md), which lists each commit and what was left.

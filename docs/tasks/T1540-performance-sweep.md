# T1540 — Performance sweep of the whole code base

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1540 |
| **Gate** | none moved (speed only; one rule fix, listed below) |
| **Owner** | Claude (project thread; the owner's ask, "use subagents to look for any performance bugs and making things faster") |
| **Prerequisites** | T312/T316/T430/T431/T650 (earlier speed work), T427 (GPU skinning), T1066 (GPU memory), T1320 (parallel loads) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; rewrite on local `main` `86e22c3c` (before) and the same tree plus only these changes (after), release builds with `perf-diag` in a private tree. The commits sit on `0f98c89f`, whose changes since `86e22c3c` are missions and enemies, not speed |

Private evidence (outside the checkout): `%USERPROFILE%\kh2-perf-20261222` (`runs` with logs, `frames.csv` and captures, `bench` with the made-up data timings, `run.ps1`, `sum.py`, `cap.py`).

## Steps

1. Seven subagents each read one area (simulation, enemies, scenes, menus, loading, sound, drawing) and listed work done again for nothing. Finished work (the prerequisites) was left out.
2. Each finding was checked in the code before it was changed. Findings that would change a value, a picture or an order were dropped.
3. Both builds ran the same unattended scenes in turn, one game open at a time, 60 FPS cap. Load is measured as the whole process's CPU time, because the PC was shared with other work.

## What changed

| Commit | Change |
| --- | --- |
| `4b7dae26` | The room echo stops working once it has died away |
| `7273457b` | The first decode of an ADPCM sound uses a channel counter instead of a division for each sample |
| `f712f220` | Hashes made only for the inspectors' reports are not made in the game |
| `f0ba25a5` | The stored digests of an installed file's parts are parsed once. The bytes read are still hashed and compared |
| `d67c8f88` | Party and Keyblade clips evaluate bones only, not every vertex |
| `525cc56f` | Scene actors, scene effects and the world map skip unchanged meshes and upload the others in place |
| `3b77184b` | A scene's actors, motions and voices are decoded on several threads; ambient beds are decoded off the game's thread |
| `44d1f45a` | An enemy's skeleton is evaluated once a tick, attack rows and traps come from tables, far pairs skip the body push test |
| `8694d0f0` | Shop and world screens add each picture once a visit (they kept a new copy at each opening) |
| `bb91a778` | A chest's item picture is read on a worker during the window's wait |
| `4d5dc175` | A mod turned off during play stops uploading its textures every tick |
| `bdcd74f2` | Nothing is gathered for code mods when none is loaded |
| `d41ce742` | Hunny Slider balloons and animated actors keep their meshes |
| `1f501457` | Rule fix: a type 8 zone leaves a group already in the asked state alone, as the original tests first. It restarted the group's effects every tick; one room uses it (eh17) |

## Measurements

CPU seconds of the whole process, for the same work:

| Scene | Before | After | Change |
| --- | --- | --- | --- |
| Story scene, autoplay (3 runs each) | 31.33, 34.20, 33.95 | 22.22, 25.34, 30.77 | 21 % less |
| Hunny Slider, 2400 frames (2 runs each) | 54.05, 50.61 | 42.17, 42.22 | 19 % less |
| Load of a Twilight Town room, tt06 (3 runs each) | 19.38, 19.09, 18.70 | 16.94, 16.38, 16.33 | 13 % less |
| Mulan crowd battle, mu07, 1500 frames (2 runs each) | 41.91, 43.08 | 40.80, 37.86 | 7 % less |

- Hunny Slider: meshes sent again fell from 17089 and 17187 to 2566 and 2565; mean busy time a frame from 7.47 and 7.54 to 4.99 and 4.79 ms.
- Crowd battle: allocations fell from 8.3 and 8.0 to 6.6 and 6.7 MB a frame. Its busy times moved more between two equal runs than between the builds, so no frame time gain is claimed.
- Made-up data, old code against new: echo in silence 36.25 to 0.28 ms for each second of sound (8.66 million samples the same); sound decode 16.5 to 12.0 (mono) and 16.6 to 11.5 (stereo) ns a sample, the same samples; attack rows 3.65 to 0.217 µs a lookup, 7550 of 7550 rows the same.
- The menu, chest picture, mod and world map changes were not timed on their own.

## Checks

| Check | Result |
| --- | --- |
| Release build with `perf-diag` of the measured tree | PASS |
| `cargo clippy` on the changed crates | no finding from this change; the earlier findings remain |
| `cargo check -p main --locked` of `1f501457` exported by itself | PASS |
| Hunny Slider pictures, before against after | PASS: 33 of 35 the same in each pair. The ones that differ also differ between two runs of the old build, except the first picture of the second pair: it was taken at tick 91 instead of 90, where Sora's motion switches |
| Story scene pictures held to 6 a second (`KH2RW_EVENT_FPS=6`) | PASS: 10 of 11 the same in the second pair; the eleventh differs as much between two runs of the old build |
| Crowd battle | PASS with a note: the mission's file is read on a worker and the mission starts on the tick the read ends (tick 1, 2 or 3), so the timer and camera can stand a tick or two apart. This wait was there before. With that shift the logged events agree as well as two runs of the old build do |
| World map, shop, chest, eh17 zone and turned off mod in the game | NOT RUN |
| Tests | NOT RUN: neither kept test covers these paths |

## Found and left

- `motion_eval` scans its constraints again for each bone; the exact order matters, so it needs an oracle run first.
- The capture motion sets (`boss.rs`) are read on the game's thread at the first use.
- The Gummi flight decodes its sounds and models one after another.
- `winmm` pads are polled every 2 ms (about 0.3 to 0.7 % of a core, estimated).
- Each movie picture is copied once more than needed (`cutscene/stage.rs`).
- Possible bug, in both builds: while Hunny Slider shows READY, Sora's motion switches between idle and the two leaning motions every one or two ticks.
- Possible bug: `Banks::insert` clears a bank's asked sounds but not its decoded ones when a bank number gets new bytes.

- **Verdict:** PASS for less CPU time in the four scenes measured, with the pictures checked above. The parts marked NOT RUN are not claimed.
- **Next:** play the parts marked NOT RUN once, then take the constraint scan with an oracle.

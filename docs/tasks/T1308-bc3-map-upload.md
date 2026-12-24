# T1308 — Opt-in compressed (BC3) upload of the map HD images

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1308 |
| **Gate** | none moved (opt-in rewrite load path; off by default, where no file choice, rule or pixel changes) |
| **Owner** | Claude (project thread, owner's approval 2026-12-15 via the project coordinator of the load-and-render review's "Trial compressed uploads on eligible static maps") |
| **Prerequisites** | T1304P (load and render review), T237 (map HD images are region crops), T024 (the CPU BC3 decode, `normalized_bc3_blocks`), T1066 (GPU memory) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02); rewrite on local `main` `419b21d4` (before) and this change on it (after), release builds in a private tree of their own; the commit sits on `375b3cac` (T1306, T1307), whose borrowed-levels `mipped_region_image` only changed this change's fallback call |

Private evidence (outside the checkout): run folders (`summary.json`, `stderr.txt`, `run.jsonl`, captures) under `%USERPROFILE%\kh2-bc3-out\runs`; the timing build's patch is not kept in Git.

## What changed

- `KH2RW_BC3_MAPS=1` (exactly `1`) turns it on; unset, nothing changes. `visual::texture_limit::compressed_maps` reads it; `device_bc` is the render device's `TEXTURE_COMPRESSION_BC`, stored by `TextureLimitPlugin` beside the texture limit.
- With it on, `room::hd_textures` keeps a map HD image that is a whole BC3 chain (`data::hd_image::read_bc3_mip_layout` admits it, two or more levels, full size a whole number of 4 x 4 blocks) as the file (`room::Bc3Image`, `Room::hd_bc3`) instead of decoding every level to RGBA. Plain-pixel DDS files, single levels and odd sizes are decoded as before.
- `room_spawn` uploads such an image with `room::bc3_region_image`: format `Bc3RgbaUnormSrgb` (sRGB like the RGBA path's `Rgba8UnormSrgb`), every level from the file, the same map sampler (`map_sampler`; a SHARP picture still gets `sharp_sampler` afterwards). A TEXA-animated environment keeps the original texture, as before.
- Whether the device takes BC3 is decided at upload, not at load: a room can load before the render device exists, and deciding at load made the same room come out compressed in one run and decoded in the next. A device without BC compression, or an image longer than the device's limit, gets the CPU decode and `mipped_region_image` at upload, as with the setting off.
- Model, effect and map-object (BOB) textures are not changed.

The setting is a rewrite design and not the exe's path: the GPU's BC3 decoder rounds texels its own way, so the picture differs slightly from the CPU decode (below), which is why it stays off unless asked for.

## Checks

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p main` (private tree: `375b3cac` plus this change) | PASS |
| `cargo clippy -p visual -p main --locked --no-deps -- -D warnings` (same tree) | `visual` PASS; `main` stops on three findings already in `375b3cac` (`boss.rs:59`, `reaction_command.rs:553`, `room_simulate.rs:850`), none in this change |
| `rustfmt --edition 2024 --check` on the changed source files | PASS |
| Tests | NOT RUN: neither kept test covers texture upload (suite trimmed, T706); the captures below are the check |
| Setting off: picture against `419b21d4` | PASS. Hollow Bastion (`area-hb01-770.json`, frame 50): 0 pixels differ in two runs. Twilight Town (`area-tt05-01.json`, frame 590): 0 pixels differ; frame 300 differs only where Sora and a Shadow move, as two runs of `419b21d4` differ there too |
| Setting on: picture against off | Hollow Bastion: 878k of 3.7M pixels differ, none by more than 2 of 255; Pride Lands (`area-lk05.json`): at most 2; Twilight Town: at most 2 on the scenery (a few pixels more where the Shadow moves). By sight, no wrong or missing texture |
| Final code on `375b3cac`, Hollow Bastion frame 50 | off: 0 pixels differ from `419b21d4`; on: the same 878k pixels within 2 as before |
| Setting on: device report | `{"event":"bc3_maps","device_bc":true}` (RTX 2070 SUPER, Vulkan) |

## Measurements

Release build with a timing line added round `hd_textures` (that line is not in the commit), 2560 x 1440, 60 FPS cap, the PC also running other programs; two runs each, alternating off and on; each area's map then sky. CPU is the decode work summed over the threads; wall is the step's own time.

| Area | HD images | Decode CPU off → on (ms) | Step wall off → on (ms) | RGBA kept off → on (MiB) | BC3 kept on (MiB) |
| --- | --- | --- | --- | --- | --- |
| Hollow Bastion (hb01) | 33 + 4 | 227, 233 → 33, 33 | 39, 44 → 7.5, 8.4 | 112.5 → 0.8 | 27.9 |
| Pride Lands (lk05) | 26 + 4 | 253, 263 → 74, 72 | 64, 58 → 35, 33 | 119.0 → 11.7 | 26.8 |
| Twilight Town (tt05) | 140 + 6 | 142, 140 → 49, 48 | 31, 31 → 18, 18 | 51.6 → 9.7 | 10.5 |

- What stays decoded with it on is the plain-pixel DDS files (20 in these three areas; `read_bc3_mip_layout` turns them down) and the original indexed textures.
- GPU memory for these images is a quarter: Hollow Bastion's process peak (GPU Process Memory, sampled once a second) 629 → 533 MiB in both runs; the other two areas' peaks moved by run as much as by setting.
- Whole-load time does not show it: the step is 30 to 60 ms of wall in a 5 to 6 s start and runs alongside the townspeople, and process CPU totals (14 to 18 s) move by more than the 0.1 to 0.2 s saved.

## Uncertainty

- Only three areas were measured and seen; areas with many plain-pixel images gain less.
- The read-ahead's memory estimate (`area::read_ahead::estimate`, left alone here as the preload work's file) does not count `hd_bc3`, whose copy of each file it keeps, so with the setting on it counts a map as smaller than it is.
- Other backends (DirectX 12) and GPUs without BC compression were not run; the fallback path at upload is untested by a run.
- No menu row: the setting is the environment variable only.

## Next

If the owner wants it in the camp Graphics page, a row that sets the same switch; matching the CPU decode to the GPU's rounding was not tried.

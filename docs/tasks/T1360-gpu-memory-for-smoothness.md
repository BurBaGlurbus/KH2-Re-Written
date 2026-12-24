# T1360 — More GPU memory for smoother doors and battles

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1360 |
| **Gate** | none moved (memory and upload timing only; no file choice, rule or pixel changes) |
| **Owner** | Claude (project thread; the owner's answer, 2026-12-15, to T1320's two held items: "spend the extra graphics memory and keep the change for battles") |
| **Prerequisites** | T1320 (speed pass: the door and battle findings), T1066 (GPU memory blocks), T1306/T1307 (area read-ahead queue, door file opens), T725 (rooms next door read ahead) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02); rewrite on local `main` `02e0d2af` (before) and this change on it (after), release builds with `perf-diag` in a private tree of their own (the commit sits on the later `main`, whose changes since do not touch these lines) |

Private evidence (outside the checkout): run folders (`summary.json`, `stderr.txt`, `run.jsonl`, `perf/frames.csv`, captures) under `%USERPROFILE%\kh2-speed-1215\runs` (`dhead`, `d1360`, `pix1360`; T1320's `sblk4-8`, `sblk8-32` for the battle figures); the picture check's switch for room changes beside captures (`KH2RW_EXP_SOAK_ROOMS`) is not in Git.

## What changed

1. **GPU memory blocks of 8 to 32 MiB** (`early_renderer::gpu_settings`), not T1066's 4 to 8 MiB. T1320 found a battle making and freeing a 4 MiB host block about 90 times, each free 1 to 3 ms on a quiet PC and up to 75 to 166 ms with the CPU loaded. The setting is the device's, so it holds everywhere, not only in battles.
2. **The next room's map pictures go to the GPU before the door.** While Sora is in an area, the area read-ahead (T725) decodes the maps its exits lead to. `area::read_ahead::upload_ahead` (an `Update` system) now also puts those maps' pictures on the GPU, up to 8 MiB of pictures a frame (at least one) and 384 MiB at once, in the order the maps were asked for; it never waits on the reader (`try_lock`). `visual::room::upload_ahead` makes each picture exactly as the room's spawn would (the HD image with its mip chain on the map sampler, else the cropped region), and the handle is kept in the room part (`Room::uploaded`). At the door the spawn takes that handle instead of making the picture again. A map dropped from the read-ahead frees its pictures with it.
   - Left to the spawn, as before: TEXA-animated pictures (their texels change), the opt-in BC3 pictures (T1308), and pictures of chunks whose descriptor has a rewrite map's flag bits (0xc000 of header word 1's high half), whose sampler the spawn may change.
   - Map objects' (BOB) and characters' textures are not uploaded ahead.

## Checks

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p main --features perf-diag` (private tree: `02e0d2af` plus this change) | PASS |
| `cargo clippy -p visual -p main --locked --no-deps --all-targets -- -D warnings` (same tree) | `visual` PASS; `main` stops only on the three findings already in `main` (`boss.rs:59`, `reaction_command.rs:553`, `room_simulate.rs:850`), none in this change |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| Tests | NOT RUN: neither kept test covers uploads or GPU memory (suite trimmed, T706); the captures below are the check |
| Pictures after doors, before against after | PASS: tt05 with room changes to tt06 (read ahead, pictures uploaded ahead), tt05 (not read ahead) and tt07, captures at ticks 560, 800, 1250, 1700 and 1990: 5 of 5 identical to the pixel in two runs each, and between two runs of each build |

## Measurements

Release builds, 2560 x 1440, 60 FPS cap, plain settings, `KH2RW_PRELOAD=1` (the nearby-rooms preload, as the launcher's setting), the six-door Twilight Town soak (tt05 → tt06 → tt05 → tt07 ...), two runs each. The first 120 live frames are left out.

| Door soak | Before | After |
| --- | --- | --- |
| Room spawn at a door read ahead (`spawn_room_ms`) | 16, 47, 37, 26 ms | 7, 12, 9, 11 ms |
| Door frames after the first (the 8 longest) | 86 to 121 ms | 62 to 94 ms |
| Frames over 50 ms | 14, 14 | 12, 14 |
| Time lost to late frames (sum over 16.7 ms) | 1372, 1762 ms | 1106, 1201 ms |
| p99 frame | 24.7, 32.3 ms | 22.7, 24.0 ms |
| Process GPU memory peak | 780, 788 MiB | 965, 989 MiB |
| Peak commit | 2302, 2341 MiB | 2485, 2468 MiB |

- The first door of a run (about 140 to 170 ms) did not change: it comes before the read-ahead has settled and read its maps. A door back to the room just left (tt05 here) is not read ahead, so it uploads at the door as before.
- What is left of a door frame is the area change itself and the textures not uploaded ahead (map objects, characters).
- Battle, from T1320 (same PC, `stress.py` loading every core): frames over 50 ms 41 and 38 with 4 to 8 MiB blocks, 31 and 26 with 8 to 32 MiB; worst frame 224 and 230 → 158 and 175 ms; GPU peak 40 MiB higher in battle, 120 MiB in a room (745 → 865 MiB). On a quiet PC the battle's frames did not differ.

## Uncertainty

- GPU memory grows by up to the 384 MiB cap of pictures for rooms Sora may never enter, plus the larger blocks; a GPU with little memory was not run. The read-ahead itself still runs only with 8 GiB of system memory or more.
- Only Twilight Town's doors were measured; worlds with larger maps reach the cap sooner.
- The rewrite-map flag check repeats bits of `data::map_write`'s flags by value.

## Next

Upload map objects' textures ahead too; a camp Graphics row to turn the uploads ahead off for small GPUs, if the owner wants one.

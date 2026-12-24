# T1320 — Whole-game speed pass: world map load on several threads

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1320 |
| **Gate** | none moved (load-time work only; no file choice, rule or pixel changes) |
| **Owner** | Claude (project thread; the owner's ask, via the project coordinator, "make the game 10x optimized and faster", read as a measured whole-game pass) |
| **Prerequisites** | T1066 (GPU memory and thrown-away work), T1306/T1307 (preload queue, door file opens), T1308 (opt-in BC3 maps), T431 (load reads), T650 (`visual::par`) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02); rewrite on local `main` `e3889a76` (before) and the changes on it (after), release builds with `perf-diag` in a private tree of their own; the commits sit on `59c9415b`, whose changes since `e3889a76` do not touch these files |

Private evidence (outside the checkout): run folders (`summary.json`, `stderr.txt`, `perf/frames.csv`, captures) and Chrome traces under `%USERPROFILE%\kh2-speed-1215\runs`; bench and analysis scripts (`bench.ps1`, `capdiff.py`, `blocks.py`, `hitch.py`, `stress.py`) beside them. The timing lines and allocator patches used for measuring are not in Git.

## What was measured first

Release build of `e3889a76` with `perf-diag`, 2560 x 1440, 60 FPS cap, plain settings; unattended runs of a test room, Twilight Town, a battle (tt13), the world map, an event, the title and a six-door soak, two runs each; `KH2_LOAD_TIMES=1` for the load stages and one Chrome trace each of the battle, world map and doors.

- **Frames:** main-thread work 3 to 4 ms and render 4.7 to 5.9 ms of the 16.7 ms frame; no system above about 0.3 ms a frame. The frame is idle more than 70 % of the time at the cap, so faster frames cannot be seen at 60 FPS.
- **Loads (from the hand-over to the first frame):** title 0.26 s, a room about 2.5 to 3 s (decode about 1.7 s: Sora's kit 752 ms, battle and abilities 447, limits 375, models 189), an event 2.4 s, the world map 3.6 to 3.7 s, the slowest.
- **World map stages:** map objects (BOB) 1.26 to 1.30 s, on one thread; landing and scenes 790 ms, mostly seven widget models read one after another; menus 357 ms; sounds, voices and camp about 390 ms.
- **Hitches:** a door's second frame is 70 to 350 ms of image uploads on the render thread plus about 115 ms of area change; in battle, 4 MiB GPU memory blocks are made and freed about 90 to 100 times, 1 to 3 ms each on a quiet PC but up to 75 to 166 ms each with the CPU loaded (eight busy processes).

## What changed

1. `visual::scenery::load` decodes the map objects on several threads (`visual::par::map_indexed`, in their table order). The decode of one object is the old loop body, moved into `bob`; its rejection messages are printed in the same order after the decode.
2. `world_map::launch::prepare` reads the landing and scene widgets' models ahead on several threads, each worker with index handles of its own (`Library::open`), before the loop that builds the widgets. The loop takes each object's read from that map; a worker that cannot open the index leaves the object to the loop's own read, as before. A read that fails stops the loop at the same object as before.

## Checks

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p main --features perf-diag` (private tree: `e3889a76` plus these changes) | PASS |
| `cargo clippy -p visual --locked --no-deps -- -D warnings` (`e3889a76` plus change 1) | PASS |
| `cargo clippy -p main --locked --no-deps --all-targets -- -D warnings` (`e3889a76` plus both changes) | stops on the three findings already in `e3889a76` (`boss.rs:59`, `reaction_command.rs:553`, `room_simulate.rs:850`, as T1308 found); none in this change |
| `rustfmt --edition 2024 --check` on the two files | PASS |
| Tests | NOT RUN: neither kept test covers loading (suite trimmed, T706); the captures below are the check |
| World map captures, after against before | PASS: 14 of 14 captures identical to the pixel in each of two runs |
| Room captures with change 1 (hb01, tt05, tt06, frames 50 and 110) | PASS: identical to the pixel |

## Measurements

Two runs each, same PC and settings; "before" is `e3889a76` with the measuring timers only.

| World map stage | Before | Change 1 | Changes 1 + 2 |
| --- | --- | --- | --- |
| Map objects (BOB decode) | 1260, 1300 ms | 361, 382 ms | (same as change 1) |
| Room and map objects | 1343, 1382 ms | 453, 463 ms | (same) |
| Landing and scenes | 796, 793 ms | 828, 786 ms | 323, 298 ms |
| Decoded | 3470, 3377 ms | 2057, 2463 ms | 1877, 2058 ms |
| First frame after the hand-over | 3692, 3594 ms | 2398, 2770 ms | 2170, 2362 ms |

- The world map now opens in about 2.2 to 2.4 s instead of 3.6 to 3.7 s, about 35 to 40 % less.
- Rooms gain little from change 1: their map objects took 6 to 126 ms and run beside the townspeople, so the room's load is decided by Sora's kit.
- The peak private working set during the world map's load rose in one run (956 MiB, against 444 MiB in the other and 0.4 to 0.7 GiB before) while several objects are decoded at once; peak commit is the same (2.5 GiB).

## Room load: the limit files (second round)

The owner asked again for the game to be faster (2026-12-15), so the room load was measured inside: in the tt13 battle room the limits' thread read and decoded its 13 limit files one after another (262 to 302 ms) before decoding its 34 sheets (already on several threads), and the room's main load then waited 312 to 363 ms for it.

3. `party_limit::load` picks its rows as before, then reads and decodes each wanted file (and its motions' events for the row's characters, its remaster banks and its effects) on several threads (`prepare_limit`, a `Library` each), and takes them in table order with the same checks as before: a file already taken or a command already taken is skipped, a file that does not read prints its error and the next row is tried.

| tt13 battle room (two runs each) | Before | After |
| --- | --- | --- |
| Limit files read and decoded | 302, 262 ms | 98, 125 ms |
| Room load waiting for the limits | 363, 312 ms | 0, 30 ms |
| Sora's kit done (from the start) | 2001, 1881 ms | 1775, 1877 ms |
| Whole decode ("Decoded in") | 2484, 2363 ms | 2262, 2397 ms |

Captures at frames 300, 900 and 1790 identical to the pixel in both runs. Most of the saving is taken back by Sora's kit, whose clip build is bound by the CPU (430 to 450 ms on eight threads during the load, 270 to 310 ms for the same build after it), so the whole decode moved by about 0.1 s, inside the run-to-run spread. `main`'s lint stops only on the three findings already there.

## Tried and dropped (no measured gain)

- Sora's kit's clip threads taking the next free clip instead of every eighth one: its reads and build together took 553 and 577 ms before, 553 and 562 ms after.
- Emptying the working set on a thread of its own: door frames unchanged (100 to 150 ms), as the cost there is the render thread's image uploads.
- Opting the process out of Windows power throttling: the frame limiter overslept as rarely as before in quiet runs.

## Held for the owner (measured, not committed)

GPU memory blocks: under CPU load, battle frames over 50 ms fell from 41 and 38 to 31 and 26 (worst 224/230 → 158/175 ms) with blocks of 8 to 32 MiB instead of T1066's 4 to 8 MiB, but the GPU peak grew by 40 MiB in battle and 120 MiB in a room (745 → 865 MiB). Keeping four empty blocks (a patched allocator) gave 35 and 31. Either undoes part of T1066's memory saving or needs a vendored allocator, so it is the owner's call.

## Uncertainty

- Load times on this PC move by several hundred ms between runs when other programs run; the gains above are larger than that spread in every pair, the first-frame figures less clearly so for change 2 alone (about 0.2 to 0.4 s).
- Only the opening world map (with its landing events) was measured; other world-map entries read other events.
- Machines with fewer cores gain less.

## Is 10x reachable?

No, not as a whole-game figure. At the 60 FPS cap the frame is already idle most of the time, so a faster frame shows only with the cap raised; loads are bounded by reading and decoding the game's own files, where this pass took the world map from 3.6 to 2.3 s. The remaining large items are Sora's kit at room load (about 0.75 s), event loads (2.4 s) and door frames' image uploads.

## Next

Sora's kit and battle tables on several threads at room load; door image uploads spread over frames (needs a change to when a room's pictures appear, so opt-in); the GPU block choice above if the owner wants it.

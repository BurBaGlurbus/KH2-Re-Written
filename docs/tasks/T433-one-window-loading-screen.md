# T433 — One window for every part, with the original's loading screen

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06/07, requested by burba through the project coordinator ("use ghidra to make the loading screen be used when loading thigns, i dont want the exe to close then launch a new part of the rewrite i want an inbetween state AND i want it to be fast loading into stuff"). Gate: P30 performance engineering and presentation; no gameplay gate moves. Prerequisites: T100 (one launcher), T324/T328 (world hand-overs), T381 (sandbox title → map), T431 (lighter source reads). Build: branch `feat/in-game-loading` from local `main` `89a6d68`, rebased onto `e0658a3` to land (measured on `cbf43f8`); package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam KH2FM build, validated at each part's start; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-loading-out\` (`chain.sh`, `survey.sh`, `probe.sh`, `trace.py`, `runs\*` traces, logs and captures, `loading-shot.png`); exe research `%LOCALAPPDATA%\KH2FinalRewrite\research\loading-20261106\loading-spec.md` with its decompiles (plain headless Ghidra 12.1.4).

## What relaunched

Every hand-over between parts closed a process and started another; the window closed and a new one opened:

| From → to | How |
|---|---|
| Launcher → title | `launcher::start_game` spawned `KH2RW title …` and hid itself |
| Title → world map (Continue), title (Demo), Load's part | the title printed `kh2fm-handoff <action>` and exited; the launcher spawned the next |
| Room → world map (world point), room door → another world, room → event (story), event → room or world map, world map landing → room | `save_files::start_next`: under the launcher a `kh2fm-next [args]` line, else `Command::new(current_exe)` |
| Room save point's Title Screen → title | `kh2fm-handoff Title` |
| Developer list: tests, boss fights, viewers; `sephiroth` chain | `launcher::spawn`, `sephiroth::part` (unchanged, see Next) |

Same-world area changes and the debug Boss page warp already loaded in place (`start_area_job_with`, the iris and a worker thread).

## What the exe shows [loading-20261106 spec]

- A world-level jump (FUN_140152990 mode 1: another world, the world map, a landing, a save-point warp) fades to black over 30 frames, loads, then fades in over 32 (2 opaque, 30 to clear; dk::Fade n = 15). A same-world change closes the 'mapj' iris (71 frames) instead.
- FUN_140156f10 flags each frame a fade layer is held black (no event owning the screen). FUN_14014e380 then draws `menu/us/pause.2ld` image 1, a Kingdom Hearts heart of 16 frames (4 × 4 cells of 32 × 32, remaster page `pause_2ld1`), in the bottom-right corner: timer +1 per held frame to 120, −8 otherwise, alpha (T − 60) / 60, frame `(counter >> 2) & 15`, 32 × 32 units 1 unit in from the corner, vertex colour ×2. A short load is plain black; there is no minimum time.
- The load ends when the file queue empties and the exit presentation is done (FUN_140152cd0).

## Changes

| Change | Where |
|---|---|
| The host: one app, window, GPU device and set of plugins for the whole run. A part (`Part`) is an install closure decoded on a worker thread; going in, it adds its resources and systems (all in `PartSystems`; `Startup` runs once at entry); leaving takes its systems out (`remove_systems_in_set`), despawns the entities it made and removes the resources it brought (Bevy's own lazily made ones stay), and resets the shared state it may change (fixed rate, clear colour, winit mode, virtual time, cursor, the 2D camera) | `source/main/src/host.rs` |
| A hand-over's `AppExit` is taken before Bevy's window backend sees it (`bevy_winit::despawn_windows` closes every window on one) | `host::catch_exit` |
| Title, world map, event, room and launcher are parts (`prepare` + install); their entry points run through the host, so a hand-over from a directly started part stays in its window too. `test_room::run(args, extension)` keeps its signature (an extension's `build_app` still gets the app) | `title.rs`, `world_map.rs`, `cutscene.rs`, `test_room.rs` (`prepare`, `prepare_with`, `room_systems`), `launcher.rs` (`prepare`, `game_flow`) |
| `start_next` and the hand-over actions (Continue, Demo, Title, Load) start the next part in place; a part that cannot load brings the launcher back with the reason. The chain test's `KH2RW_CHAIN_ARGS_*` still apply | `save_files.rs`, `host::handoff`, `launcher::game_flow` |
| The loading screen: black, the heart as above, and the 2 + 30 frame fade-in when a part goes in. The room's own area loads count as held black too (`loading_screen::hold`). The heart is read from the install once, beside the game | `source/main/src/loading_screen.rs` |
| The launcher's window is the game's: it opens at once (black) and the launcher draws nothing until it has a choice or a problem to show (a hidden window ran no frames) | `launcher.rs` (`shown`) |
| While the title shows, the world map (its one row's part) decodes ahead; Continue finds it ready | `host::likely_next` |
| The 2D layer's camera can be set per part (the world map lays it over its 3D view) | `visual::overlay::configure_camera`, `Ui2dCamera` |
| `KH2RW_TRACE=<file>`: wall-clock marks (hand-over, part ready, first frame) for timing across processes and inside one; `KH2RW_LOADING_SHOT=<png>`: one capture of a load once the heart is fully shown | `load_timer::trace`, `loading_screen.rs` |
| Bevy's `debug` feature, for type and system names (the host keeps the engine's own resources by name; panics name their system) | `source/main/Cargo.toml` |

Tried and not kept: remembering a session's admission for the process's later parts. It broke `sessions_verify_each_package_byte_read_against_its_chunk` ("a changed executable fails a fresh session"), which encodes the rule that a remembered result is not proof, so each part verifies the install again as before.

## Measurements

Method: `chain.sh` runs the game as a double-click does (no arguments) with `KH2RW_CHAIN=1`: title autoplay chooses Continue, world-map autoplay lands (`--decide`), the field runs 600 frames. `KH2RW_TRACE` marks the hand-over (or the launcher's spawn) and the next part's first frame; the time between them is the load. The base is the same commit without the host (local main `cbf43f8` plus the trace marks). Two alternating runs each, other sessions' builds running on the PC.

| Hand-over | Before (new process) | After (in place) |
|---|---|---|
| Launcher → title | 843, 894 ms | 519, 427 ms |
| Title → world map (Continue) | 6,268, 6,201 ms | 192, 134 ms (decoded ahead) |
| World map → field landing (Twilight Town, enemies placed) | 3,236, 2,981 ms | 2,832, 2,898 ms |

Room → room and into battle, the room survey from Twilight Town (`survey.sh`, area loader worker time, base before the rebase): Twilight Town areas 4/5/6 271/343/419 ms before, 280/550/384 ms after; Axel's arena (tt 20) 237 → 280 ms; Xemnas's (eh 19) 233 → 228 ms. That path is unchanged and these differ within run-to-run spread. A load under one second shows black only, as in the exe.

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy --workspace --all-targets --locked --features main/skate3 -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1,307 passed, 0 failed after the rebase onto `e0658a3`; new tests: a part takes its systems, resources and entities with it; the same part goes in again fresh; the heart's timer, frame and arrival fade; unattended options |
| `cargo test --workspace --locked --features main/skate3` | PASS: 1,329 passed |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS |
| Whole chain, launcher → title → world map → field, one process and window | PASS: one process id in every trace (`runs\fn1`, `fn2`), exit 0 |
| Title run on its own under the host (autoplay captures) | PASS: captures drawn as before (`runs\t4`) |
| A scripted run reaches the loading state | PASS: `loading-shot.png`, black with the heart bottom-right during the world map → field load |
| Room survey on local main `cbf43f8` (base and new) | FAIL in both builds: `soak_tour::survey` reads a mesh that is now render-world only (bevy_mesh "Mesh has been extracted to RenderWorld"); not caused here |

## Uncertainty

- The heart's pixel rectangle uses the startup render values; the exe's runtime device values were not read, and it was not compared with footage.
- Teardown is generic: a resource a part inserts at run time is removed with it; a plugin's resource made lazily outside Bevy's crates would be removed too. None was seen in the chain, but the event player, a door between worlds, a story event and the save point's Title Screen were not run in place.
- A panic in any part now ends the game; before, a child's crash left the launcher showing the problem.
- Times were taken with other sessions building on the PC.

## Verdict

PASS for one window and process through the game's hand-overs, the original's loading presentation, and faster loads into the title and the world map. The field landing is about as fast as before.

## Next

- The field's decode (about 2.8 s: Sora's kit, battle tables, magic, sound banks) could run its stages side by side or keep the parts every field shares between loads; `test_room.rs` was being changed by another session, so it was left.
- Run the event, door, story and save-point Title Screen hand-overs in place; the developer test list, viewers and `sephiroth` chain still start processes.
- The room survey's render-world mesh panic on main.

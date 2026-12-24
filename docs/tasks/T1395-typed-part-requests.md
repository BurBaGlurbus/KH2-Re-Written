# T1395: parts hand over typed requests (#205)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | code health only (issue #205); no gameplay gate advanced, no game rule changed. |
| **Owner** | Claude (issue thread #205, for burba). |
| **Prerequisites** | T433 (one window host), T1076 (chain tests' added arguments). |
| **Build/source identity** | local main after ee43beb5; worked in a private scratch clone and landed here. No run touched the installed source beyond the usual read-only source check. |

## What changed

Scene changes passed `host::Request { program: String, args: Vec<PathBuf> }` between parts: each writer formatted a command line and each part parsed it again on the load worker.

`host::Request` is now a typed enum, one variant per part, each with its options as a struct of paths and plain values:

| Variant | Options |
| --- | --- |
| `Launcher` | `launcher::LauncherOptions` (developer tests, a problem to show) |
| `Title` | `title::TitleOptions` (paths or the launch file, autoplay plan, Theater/Cutscenes resume rows) |
| `WorldMap` | `world_map::WorldMapOptions` (landing field config, save image, Gummi result, ...) |
| `Event` | `cutscene::EventOptions` (event or made scene, Theater queue, then-title/room/map, ...) |
| `Ending` | `ending::EndingOptions` |
| `Gummi` | `gummi_flight::GummiOptions` (with the world map to go back to as `WorldMapOptions`) |
| `Room(RoomKind, ...)` | `test_room::RoomOptions` (`room`, `talk`, `play`, `tt`, `eh`) |

- One reader of a part's command line, `Request::from_command_line(program, args)` (public), used where a command line really comes in: the process's own arguments (`host::run_command_line`, `run_program`), Android's start, `Request::add_args` for a chain test's `KH2RW_CHAIN_ARGS_<PROGRAM>`, and a developer launch file's `options` (read by each part's `add_flags`). The per-part readers are the old parsers turned into `Options::from_args` / `add_flags`; nothing was parsed twice.
- Writers build typed values: the title's menus, demo, Theater and Cutscenes rows; events' then-title/room/map, Theater queue, ending; the ending's next scene and title; the world map's Gummi flight and return; field landings, decode-ahead (compared with `==`), doors to other worlds, the world map from a field; the launcher's in-window game flow (`install::test_request`, beside `test_args` for child programs).
- `unattended()`, `program()`, `source_paths()` and `config_path()` are methods on `Request`; the crash detail records the request's `Debug` form.
- Every file read stays where it was, in each part's `prepare` on the load worker: save images (`--load-image`), launch files (a part started with no paths), configs. `parse_room_options` had side effects (boss fight, magic tour switches) and read the save image while parsing; those now happen at the start of the room's decode, in the same order.
- Removed: `Request::from_strings`, `save_files::start_next` (its out-of-process and `kh2fm-next` branches were unreachable: every part runs in the host), `party_room::notice_arg`, `theater::cursors_arg`, `ending::chain_args`.

## Left on strings, and why

- `kh2fm <program> ...` itself, Android's start and the launcher's child programs (`test_args`, `spawn`, `sephiroth`, model/image viewers): real process boundaries.
- A room extension's (`RoomExtension`) command line: the extension takes its own options from it before the room reads the rest (`prepare_with`).
- Launch files' `options` lists and chain-test environment arguments: text by nature, read by the parts' own `add_flags`.
- The launcher still reads `kh2fm-next` lines from a child program; no part writes one now.

## Behaviour notes

- A bad option is now refused at the process start, before the window opens, instead of in the part's decode.
- `--theater`, `--cutscenes` and `--journal` values that do not parse are errors (were ignored).
- A Gummi result with a negative score or medal count goes to the world map as 0 (the string hand-over made the world map refuse it).
- `Request` is `Clone + Debug + PartialEq`, not `Eq`: event resume places and capture times are `f32`.

## Other repositories

- Mythril-Studio `studio/src/lib.rs:4723` (`no_other_part`): `request.program` becomes `request.program()`. Nothing else there uses what changed (`install::test_args` is unchanged).
- Kingdom-Hearts-Connected: no checkout on this PC to search; its engine copy will need the same change when it next syncs.
- `modding/` and the multiplayer mod use no host requests.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --all-targets --locked`, each part | PASS |
| `cargo fmt --all --check` | FAIL only on `source/main/src/test_room/summon.rs:1332`, not touched here (already unformatted on main); PASS for this change's files |
| `cargo clippy -p main --all-targets --locked -- -D warnings` | FAIL before `main`: two lints already on main in `source/data/src/worlds.rs` (308 `chunks_exact`, 342 manual checked division). Without `-D warnings`, `main` shows three warnings, all in files this change does not touch (`test_room/boss.rs:59`, `test_room/reaction_command.rs:566`, `world_map/made.rs:222`) |
| `cargo test -p main --locked --lib host::request::tests::command_lines_read_into_their_parts` (a room, `room talk`, an event that goes back to the title, a title, refusals) | PASS (1 passed) |
| Smoke `cargo run -p main --locked --bin KH2RW -- room <root> <manifest> <arena config> --frames 180` (the source check, the room's decode and 180 frames through the new request path) | PASS: decoded in 3.9 s, first frame, exit 0 after 36 s with the build. (`cargo run -p main -- --frames 180` runs the `smoke` binary, which does not reach the host.) |
| Full suite | NOT RUN (project rule) |
| Scene changes by hand (title, Continue, landing, door, events, Gummi) | NOT RUN |

## Uncertainty

The hand-overs were checked by compiling and by the one round-trip test, not by playing each chain; a field or option a writer used to pass as text and that a typed writer now leaves at its default would show only in play.

## Verdict

PASS at build and unit-test level; scene changes in play NOT RUN.

## Next

Mythril-Studio's one-line change above; play the title → world map → landing → door chain once.

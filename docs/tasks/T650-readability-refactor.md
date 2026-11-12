# T650 — Readability refactor: the largest files split by subject, the perf record restored

Owner Claude, 2026-11-12, briefed by the project coordinator for burba ("change anything you need to change"; readability, optimization and speed, with 1:1 parity). Gate: P30 maintenance and performance engineering; no gameplay gate moves. Prerequisites: T230, T312, T316, T427, T430, T431 (the earlier speed passes), T433 (the one-window host). Build: worktree `C:\Users\ANIMA\kh2-refactor-wt`, branch `refactor/readability-speed` from local `main` `f13e3443`, package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam KH2FM build, validated at each run; the install was only read.

The number T650 stays clear of the issue thread's T6xx sequence on `main`. Private evidence (outside the checkout): `%USERPROFILE%\kh2-refactor-out\` (`runs\*` captures, logs and frame records, `ci-base\` and `ci-head\` check logs, the Chrome trace and its summary, `tools\` with the split scripts and their mappings). Numbers are in [the results](../perf/results.md#readability-refactor-t650).

## What was measured first

- Baseline on `f13e3443`: `cargo fmt --check` and both clippy runs PASS (the T560 `magic_tour.rs` breakage noted in the brief is already gone); `cargo test` 1,682 passed; `cargo build` PASS; the Skate 3 workspace tests stopped at one real-time test (below).
- The test room's unattended autoplay (arena config 07, 9,400 ticks at the 60 FPS cap): first frame 2.24 to 2.41 s, process CPU 55.5 to 61.0 s a run.
- Between two runs of the same build, the log differs only in timing-driven records (`pose_jump`/`pose_switch`, one sound fade, a HashMap-ordered `enemy` field) and 5 of 148 captures (an effect burst's phase, the camp menu models' idle on real time). This is the parity oracle: a change passes when base against new looks like base against base.
- A `perf-trace` run (8,566 frames after the first 20 s): the main thread is busy about 3.1 ms a frame (the rest is the cap's sleep), the render app about 3.8 ms, nearly all in Bevy's render pipeline. The rewrite's own systems total under 1 ms: mesh uploads 0.18 ms, the party's `present` 0.17 ms, Sora's `present` 0.13 ms, everything else under 0.06 ms. The earlier passes (T230 to T431) already took the large items.
- Readability: `test_room.rs` held 19,772 lines in one file; `player/src/lib.rs` one 2,876-line `impl Player`; `pause_menu.rs` one 2,122-line `impl Camp`; `world_map.rs`, `party_room.rs`, `sysobj.rs` and `area.rs` 2,600 to 4,700 lines each; 43 inline test modules of 200 to 2,759 lines sat inside the files they test.

## Changes

Every move is made by a script (`tools\split_hub.py` with a JSON mapping, private), so it can be made again on a newer `main` instead of merged by hand. Items keep their text; only visibility widens where a sibling needs it (private to `pub(super)`, or `pub(crate)` at a crate root, which is what private meant there; private fields of moved structs to `pub(super)`). A split file re-imports every moved name explicitly with its old visibility, so paths such as `test_room::Game` resolve as before and name lookup in the file and its children is unchanged. The regenerated split of `test_room.rs` is byte-identical to the commit.

| Commit | Change |
|---|---|
| `7967fc02` | 43 inline test modules of 200+ lines (and `gauge.rs`'s test-only `reference`) move to `<module>/tests.rs`; parent files lose 16.6k lines |
| `08902b7e` | `test_room.rs` 19,772 → 211 lines: 22 modules by subject (`room_config`, `room_load`, `room_spawn`, `room_state`, `room_simulate`, `room_enemy`, `room_effects`, `room_sound`, `room_music`, `room_area`, `room_camera`, `room_hud`, `room_input`, `room_present`, `room_launch`, `clip_poses`, `camp_load`, `camp_menu`, `menu_models`, `field_npcs`, `screen_compose`, `skate_view`) |
| `b19251e8` | `impl Player` moves into `player::controller::{tick, locomotion, commands, reactions, hang}`; `lib.rs` 3,850 → 1,349 |
| `3eac4e70` | `impl Camp`'s pages move into `pause_menu/{top_page, status_page, config_page}.rs`; `pause_menu.rs` 3,027 → 1,317 |
| `80528665` | `party_room.rs` 4,734 → 2,096: `party_room/{loading, weapons, hits, bodies}.rs` |
| `7f702bf7` | `main/src/world_map.rs` 4,692 → 1,619: `world_map/{loading, setup, gummi_run, world_landing, cursor_lock, map_events, present, launch}.rs` |
| `0008b4fc` | `impl Sysobj` (enemy objects): `sysobj/{motions, frame, air, script_state}.rs`; `sysobj.rs` 2,666 → 1,144 |
| `7fbe8938` | `impl AreaSource`: `area/{loading, places}.rs`; `area.rs` 2,674 → 1,437 |
| `b4ba3ccf`, `383cd4bb` | The `--perf` frame record works again: since T433 no part added `PerfPlugin`, so the flag was accepted and ignored. `host::run` adds it from the first request's arguments (perf-diag builds only); `frames.csv` gains `slept_ms` (the cap's sleep); a part change no longer underflows its fixed-tick count |
| docs | [folder-guide.md](../folder-guide.md) points at the new modules |

No game rule, camera, sound, control or presentation code changed; original-address notes moved with their routines.

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1,682 passed, 0 failed (the base: 1,682) |
| `cargo build --locked` | PASS |
| `cargo clippy --workspace --features main/skate3 --all-targets --locked -- -D warnings` | PASS3 |
| `cargo test --workspace --features main/skate3 --locked` | PASS: 1,682 passed, 0 failed (the base: 1,682)3 |
| Test-room autoplay, base (`f13e3443` + the perf-record patch) against the branch head `7fbe8938`, one quiet run each | PASS: unmatched log records only of the kinds that differ between two base runs (`pose_jump` 97/92, `pose_switch` 2/2, `capture` 1/1, `enemy` 1/1) and none of hits, damage, sounds, actions or menus; 144 of 148 captures identical, the other 4 the effect-phase and menu-idle frames that also differ base against base |
| Cost of the same pair | Process CPU 61.0 s (base) against 57.8 s (head); first frame 2,411 against 2,321 ms; allocations 2,741 against 2,740 a frame, 1.26 MiB both; meshes modified 10.5 against 10.3 a frame. All inside the spread between base runs (CPU 55.5 to 61.0 s): no change, as expected of moved code |
| Release build of the main crate after one edit | 113 to 160 s on the branch, 145 s on the base: the same |

## Uncertainty

- The Skate 3 workspace test run on the base stopped at `frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, a real-time test, while other builds loaded the PC; run again on the quiet PC, the base's `frame_limit` tests pass (4 of 4). The branch's run passed it.
- One parity run per build: the moved code cannot change behaviour, but only the test room's scripted run was played; Station Plaza, the world map, the camp pages and enemy scripts were exercised only by the unit tests and that run.
- The `busy` figure in `frames.csv` (frame minus the cap's sleep) includes waiting on V-Sync and the GPU when the room presents with V-Sync (a cap at or under 60); it is not a CPU measure. Process CPU time is.
- `--uncapped` no longer lifts the cap: the room maps it to the settings' default, 60. Left as it is (the owner's frame settings).
- No speed change beyond the tooling: the trace leaves no item of the rewrite's own code above 0.2 ms a frame that can change without changing pixels.

## Verdict

PASS for the readability refactor (nine scripted moves, same behaviour in the test room, same cost) and for the restored perf record. NOT RUN: a speed change; see Next.

## Next

- GPU skinning of the Keyblade and the party's weapons (CPU-skinned and uploaded every frame: about 0.2 to 0.3 ms of the party's and Sora's `present` plus mesh uploads). It rounds differently from the CPU (T427), so pixels can move slightly: an owner decision against 1:1.
- Engine-side render cost (Bevy's pipeline, about 3.8 ms a frame): bindless materials (open since T316).
- The remaining large single functions (`room_launch::prepare_with` 1,770 lines, `room_simulate::simulate` 1,807, `room_load::load` 1,251, `party_room::tick` 1,059) need hand refactoring with behaviour checks; moving files does not shorten them.

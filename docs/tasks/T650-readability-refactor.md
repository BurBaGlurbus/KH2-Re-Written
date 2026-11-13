# T650 — Whole-code-base refactor for readability, speed and load time

Owner Claude, 2026-11-12, briefed by the project coordinator for burba ("change anything you need to change";
readability, optimization and speed, with 1:1 parity), then widened by burba to the whole code base, every mode
measured, and GPU skinning of the remaining CPU-skinned models. Gate: P30 maintenance and performance engineering; no
gameplay gate moves. Prerequisites: T230, T312, T316, T427, T430, T431 (the earlier speed passes), T433 (the
one-window host). Build: worktree `C:\Users\ANIMA\kh2-refactor-wt`, branch `refactor/readability-speed`, rebased onto
local `main` `6982f083` (T604), package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam
KH2FM build, validated at each run; the install was only read. Not merged and not pushed: burba holds the merge.

The number T650 stays clear of the issue thread's T6xx sequence on `main`. Private evidence (outside the checkout):
`%USERPROFILE%\kh2-refactor-out\` (`runs\*` captures, logs and frame records; `ci-*\` check logs; the Chrome trace
and its summary; the allocation-stack and CPU-sample profiles; `review\coverage-*.md`, the per-file review notes;
`tools\` with the split scripts, their mappings, the patch scripts and the comparison tools). Numbers are in
[the results](../perf/results.md#readability-refactor-t650); the per-crate coverage is in
[T650-coverage.md](T650-coverage.md).

## Method

- **Parity oracle.** Each mode is played unattended by the same build twice; what differs between those two runs
  (timing-driven records such as `pose_jump`/`pose_switch`, sound fades, a HashMap-ordered `enemy` field, an effect
  burst's phase, the camp models' idle on real time) is noise. A change passes when base against new looks like
  base against base: no unmatched hits, damage, actions, menus or sounds beyond that, and captures identical or
  differing only where base runs differ too.
- **Cost.** Per-frame allocations and bytes (`perf-diag` builds' `frames.csv`, after the first 120 frames) are exact
  and repeatable; process CPU and busy time move 10 to 20% between runs because other sessions build on this PC, so
  CPU is compared in alternating pairs and called a change only when it is larger than that spread.
- **Profiles.** A private probe build (not committed) records the allocating call stacks and samples the main
  thread's stacks; every speed change below targets an item those profiles showed.
- **Moves by script.** File splits are made by `tools\split_hub.py` with a JSON mapping (private), so they can be
  remade on a newer `main` instead of merged by hand. Items keep their text; only visibility widens where a sibling
  needs it; a split file re-imports every moved name, so paths such as `test_room::Game` resolve as before.

## Changes

| Commit | Change |
|---|---|
| `4cb2abe3` | 43 inline test modules of 200+ lines move to `<module>/tests.rs`; parent files lose 16.6k lines |
| `9c072e2d` | `test_room.rs` 19,772 → 211 lines: 22 modules by subject (`room_config`, `room_load`, `room_spawn`, `room_state`, `room_simulate`, `room_enemy`, `room_effects`, `room_sound`, `room_music`, `room_area`, `room_camera`, `room_hud`, `room_input`, `room_present`, `room_launch`, `clip_poses`, `camp_load`, `camp_menu`, `menu_models`, `field_npcs`, `screen_compose`, `skate_view`) |
| `b9ffd73e` | `impl Player` (2,876 lines) moves into `player::controller::{tick, locomotion, commands, reactions, hang}` |
| `ba73576e` | `impl Camp`'s pages: `pause_menu/{top_page, status_page, config_page}.rs` |
| `b64abcf9` | `party_room.rs` 4,734 → 2,096: `party_room/{loading, weapons, hits, bodies}.rs` |
| `6495a9b3` | `main/src/world_map.rs` 4,692 → 1,619: eight modules (`loading`, `setup`, `gummi_run`, `world_landing`, `cursor_lock`, `map_events`, `present`, `launch`) |
| `2ceb3802` | `impl Sysobj` (enemy objects): `sysobj/{motions, frame, air, script_state}.rs` |
| `b6deff27` | `impl AreaSource`: `area/{loading, places}.rs` |
| `7145a870`, `ca8d4f14` | The `--perf` frame record works again (since T433 no part added `PerfPlugin`); `frames.csv` gains `slept_ms`; a part change no longer underflows the fixed-tick count |
| `9c2ca88e` | Since T433 the host installs a part after `LowCostPlugin` ran, so the part's schedules ran on Bevy's multi-threaded executor again; the host now makes them single-threaded after each install, as T312 meant. It also strips `--perf <dir>` before a part parses its arguments (the world map, Gummi, event and title parsers rejected it) |
| `10cbedcb` | `visual::env`: about 20 environment switches read per tick or frame are read once and kept |
| `ca4456ca` | Motion evaluation decoded about 20 tables of the motion on every call; an `EvalPlan` per motion decodes them once (`data::motion_eval`) |
| `21313f64` | The effect VM borrows its program and part lists instead of copying them per instance per tick; frame lists keep their capacity |
| `0c1c8240` | The HUD canvas keeps its GPU buffers and rewrites them; glow bind groups are cached by their inputs |
| `3a1fd857` | Collision: polygon corners and found lists on the stack (`Few<T, N>`), gather lists pooled; enemy scripts: thread names on the stack, children run in place |
| `d110ad63` | The closed camp menu built all its pages' inputs every tick; it now builds them only when the menu is open (`camp_inputs`) |
| `58516d54` | Sora's `present` reuses its bone/joint/chain buffers; HUD and log records built only when a log is open; mesh writes at exact length; reverb wraps without `%` per sample |
| `4bfb91fe` | Load time: library lookups by hashed name instead of scanning all six indexes; `03system.bin` read once per area open (was 4×); font archives read once (`hud::load_fonts`) |
| `e5100883` | Readability: the room's option parsing leaves `prepare_with` (`parse_room_options`) |
| `031c8848` | HUD frame lists pre-sized from the last frame; OMD/shape records and effect sprite lists on the stack or reused |
| `64e3fc32` | The name lookup map lives with the shared index records (one map, not one per library: a first try cost 210 MiB in the world map) |
| `cd09f70f` | The world map's actor present and mesh uploads stop allocating per part and per mesh (one arena per frame) |
| `a5748a29` | Readability: `simulate`'s camera step becomes `camera_tick` |
| `883860c6` | Spell effects take their pose snapshot only when an effect starts or runs |
| `547a2072`, `0de4e94a` → reverted by `5a3f85a6`, `d457f1d6` | GPU skinning of Sora's Keyblades and of the world map's actors (below) |

No game rule, camera, sound, control or timing code changed; original-address notes moved with their routines.

## GPU skinning (burba: "Yes, move them to the GPU")

Tried for the Keyblade (`547a2072`) and the world map's actors (`0de4e94a`), each in its own commit, with skinned
see-through parts keeping their posed sort centres. Both are reverted: with them, unattended test-room runs went
black (uniform captures) after the camp menu in two of five runs, and the final room's captures 146 and 148 were
black; the same build with `KH2RW_CPU_SKIN=1` was clean. The likely cause (not proven) is that both models toggle
visibility (the Keyblade drawn and sheathed, map actors shown and hidden), which can leave Bevy's skin data stale.
So no model moved to the GPU in this pass and no pixels moved because of it. Not tried:

- Townspeople: their motions are baked into vertex frames (`field_npcs`, `npcs.rs`), so there is no skin to upload;
  moving them needs a joint path first.
- Donald's and Goofy's weapons: they share their member's root `SkinPose`, and Goofy's shield leaves his hand when
  thrown; same visibility toggling as the Keyblade.
- Menu models and summons: same path as the Keyblade; waiting on the black-frame cause.

## Measurements

Alternating pairs, base `6982f083` with the restored perf record against the branch head, on a loaded PC (other
sessions building). Allocations a frame are exact; CPU and first frame are within the run-to-run spread unless
said.

| Mode | Allocations / frame | MiB / frame | Process CPU s | First frame ms | Peak private MiB |
|---|---|---|---|---|---|
| Test room autoplay (Station Plaza arena, 9,400 ticks) | 2,592 → 2,455 | 1.20 → 1.02 | 69.5 → 68.1 | 2,600 → 2,204 | 1,131 → 1,154 |
| Twilight Town tour (area changes) | 2,935 → 2,747 | 1.53 → 1.30 | 80.0 → 81.6 | 3,098 → 2,993 | 1,348 → 1,334 |
| Party battle | 4,610 → 4,097 | 2.08 → 1.73 | 28.5 → 27.8 | 2,948 → 2,716 | 1,424 → 1,428 |
| Magic tour | 2,216 → 1,974 | 0.97 → 0.78 | 110.2 → 96.2 | 3,508 → 2,447 | 1,041 → 1,045 |
| Drive tour | 4,192 → 3,536 | 1.90 → 1.63 | 331.3 → 339.8 | 2,913 → 5,316 (load) | 1,413 → 1,425 |
| World map (three pairs) | 9,976–11,980 → 4,906–5,358 | 8.4–9.8 → 3.3–3.6 | 22.0/26.5/26.4 → 20.1/23.1/25.7 | — | 2,223–2,259 → 2,020–2,238 |
| Gummi flight | 1,211 → 1,208 | 0.27 → 0.26 | 40.3 → 30.6 | — | 698 → 714 |
| Cutscene (event) | 5,985 → 5,720 | 3.75 → 2.44 | 30.5 → 27.5 | — | 744 → 770 |
| Title | — | — | 9.3 (head only) | — | 939 |

The Gummi and event "head" runs are from the build that still held the two GPU commits (neither mode draws the
Keyblade; the world map actors are not in either); the other rows are from the reverted head. The drive tour's
first frame and CPU were taken while another build loaded the PC (its base-vs-head events differ only in timing
records).

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1,682 passed, 0 failed |
| `cargo build --locked` | PASS |
| `cargo clippy --workspace --features main/skate3 --all-targets --locked -- -D warnings` | PASS |
| `cargo test --workspace --features main/skate3 --locked` | PASS: 1,704 passed, 0 failed |
| Test room, base against head | PASS: unmatched records only `pose_jump`, `slot_sound_fade`, `capture`, `enemy` (kinds that differ base against base); 136 of 148 captures identical, the others the effect-phase and menu-idle frames |
| Twilight Town | PASS: unmatched gameplay records within one record of each other per kind (`sound` 137/144, `sound_moved` 49/52, `drive_effect` 16/17), the same spread two base runs show on the loaded PC; 108 of 148 captures identical |
| Party battle | PASS: the battle has two outcomes that depend on timing; one head run is identical to a base run (10 of 10 captures, no gameplay record unmatched), and two base runs differ from each other as much as the other pair |
| Magic and Drive tours | PASS: unmatched records only timing kinds (`pose_jump`, `pose_switch`, `slot_sound_fade`, `sound_moved` ±3), the Drive run's one capture differs |
| World map | PASS: one base/head pair has all captures identical; two base runs differ in captures 08, 12, 13 and two head runs in 02, 03, 06, 12 |
| Gummi, event | PASS on captures (1 and 11 differ, the moving-camera frames); these parts write no gameplay log |

## Not measured

- Skate 3: the mode needs the player's input; no unattended run. Its crates pass clippy and tests.
- Launcher start and cold start: the launcher waits for a click; a cold start needs the file cache flushed, which
  this PC's other sessions undo. The title row is the closest measure.
- The camp menu on its own (it is inside the test-room autoplay's run).

## Uncertainty

- **Behaviour finding, not changed:** `main/src/cutscene/fx.rs` steps running effects in `HashMap` order with one
  shared RNG, so which effect gets which random numbers changes from run to run when two run at once. Fixing it needs
  the executable's order (not traced).
- CPU and first-frame figures carry the 10 to 20% load spread; the allocation figures are larger than it, the magic
  tour's CPU (-13%) and the Gummi flight's (-24%) are single pairs at or past its edge, not proven gains.
- The GPU black-frame cause is a likely cause, not a proven one.
- Twilight Town and the battle have the widest run-to-run spread; their parity rests on that spread, not on
  identical runs (except the one identical battle pair).
- `main` has six newer commits (T604 to T611) touching `test_room.rs`, `party_room.rs` and `host.rs`; the branch
  needs its scripted splits redone on them before a merge.

## Verdict

PASS for the readability splits, the restored perf record, the single-threaded part schedules and the speed and
load-time changes listed (fewer allocations in every measured mode, the same gameplay). FAIL for GPU skinning in this
pass (reverted). NOT RUN: Skate 3, launcher and cold-start measurements.

## Next

- Rebase onto `main` (redo the splits with the scripts) when burba approves the merge.
- Find the black-frame cause of GPU-skinned models that hide and show, then move the Keyblade, the party's weapons,
  menu models and summons; townspeople need a joint path first.
- Hand-split the remaining large functions (`room_launch::prepare_with`, `room_simulate::simulate`'s deck section,
  `room_load::load`, `party_room::tick`, `combat_tick`, `drive_fx::tick`) with behaviour checks.
- Load time: model bytes are parsed four to six times per model at load; voices decode one after another.
- Engine-side render cost (Bevy's pipeline, about 3.8 ms a frame): bindless materials (open since T316).

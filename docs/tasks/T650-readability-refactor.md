# T650 — Whole-code-base refactor for readability, speed and load time

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12 to 2026-11-13, briefed by the project coordinator for burba ("change anything you need to change"; readability, optimization and speed, with 1:1 parity), then widened by burba to the whole code base, every mode measured, GPU skinning of the remaining CPU-skinned models ("Yes, move them to the GPU"), the giant functions split by hand, and the world map's loading screen held until its shaders are ready ("Yes, hold the loading screen"). Gate: P30 maintenance and performance engineering; no gameplay gate moves.

Prerequisites: T230, T312, T316, T427, T430, T431 (the earlier speed passes), T433 (the one-window host), T614 (character shadows). Build: worktree `%USERPROFILE%\kh2-refactor-wt`, branch `refactor/readability-speed`, rebased onto local `main` `d3937e2d` (T630), package 0.1.2, Rust 1.99.0 Windows MSVC, Bevy 0.19.1. Source: the selected Steam KH2FM build, validated at each run; the install was only read. Not merged and not pushed: burba holds the merge.

The number T650 stays clear of the issue thread's T6xx sequence on `main`. Private evidence (outside the checkout):
`%USERPROFILE%\kh2-refactor-out\` (`runs\*` captures, logs and frame records; `ci-*\` check logs; the Chrome trace
and its summary; the allocation-stack and CPU-sample profiles; `review\coverage-*.md`, the per-file review notes;
`tools\` with the split scripts and maps, `split_simulate.sh` and `split_load.sh` (the hand splits, replayable on a
newer `main`), `extract_let.py` / `extract_stmt.py` / `extract_block.py`, the patch scripts, `mode.ps1`,
`measure.ps1`, `launcher_time.ps1`, `wm_hold_test.ps1` and the comparison tools). Numbers are in
[the results](../perf/results.md#readability-refactor-t650); the per-crate coverage is in
[T650-coverage.md](T650-coverage.md).

## Method

- **Parity oracle.** Each mode is played unattended by two builds; what differs between two runs of one build
  (timing-driven records such as `pose_jump`/`pose_switch`, sound fades, a HashMap-ordered `enemy` field, an effect
  burst's phase, the camp models' idle on real time, the NPC tour's start tick, the party battle's two outcomes) is
  noise. A change passes when old against new looks like old against old: no unmatched hits, damage, actions, menus
  or sounds beyond that, and captures identical or differing only where two old runs differ too.
- **GPU skinning** is checked on one exe with `KH2RW_CPU_SKIN=1` (the CPU path) against the default, so only the
  skinning differs; pixel differences are named below.
- **Cost.** Per-frame allocations and bytes (`perf-diag` builds' `frames.csv`, after the first 120 frames) are exact
  and repeatable; process CPU and busy time move 10 to 20% between runs on this PC (other sessions build on it), so
  the final figures are three alternating runs per mode with the median and the range.
- **Moves by script.** File splits are made by `tools\split_hub.py` with a JSON mapping (private), hand splits by
  `split_simulate.sh` / `split_load.sh`, so they are remade on a newer `main` instead of merged by hand (done twice:
  onto T604 and onto T630).

## Changes

| Commit | Change |
|---|---|
| `5ada15fb` | 43 inline test modules of 200+ lines move to `<module>/tests.rs`; parent files lose 16.6k lines |
| `25a5187b` | `test_room.rs` 19,772 → 219 lines: 22 modules by subject (`room_config`, `room_load`, `room_spawn`, `room_state`, `room_simulate`, `room_enemy`, `room_effects`, `room_sound`, `room_music`, `room_area`, `room_camera`, `room_hud`, `room_input`, `room_present`, `room_launch`, `clip_poses`, `camp_load`, `camp_menu`, `menu_models`, `field_npcs`, `screen_compose`, `skate_view`) |
| `92692927` | `impl Player` (2,876 lines) moves into `player::controller::{tick, locomotion, commands, reactions, hang}` |
| `910df139` | `impl Camp`'s pages: `pause_menu/{top_page, status_page, config_page}.rs` |
| `0389421f` | `party_room.rs` 4,734 → 2,096: `party_room/{loading, weapons, hits, bodies}.rs` |
| `3255c295` | `main/src/world_map.rs` 4,692 → 1,619: eight modules (`loading`, `setup`, `gummi_run`, `world_landing`, `cursor_lock`, `map_events`, `present`, `launch`) |
| `b45210de` | `impl Sysobj` (enemy objects): `sysobj/{motions, frame, air, script_state}.rs` |
| `95384ee7` | `impl AreaSource`: `area/{loading, places}.rs` |
| `8bc8123e`, `90f50039` | The `--perf` frame record works again (since T433 no part added `PerfPlugin`); `frames.csv` gains `slept_ms`; a part change no longer underflows the fixed-tick count |
| `7e4c1462` | Since T433 the host installs a part after `LowCostPlugin` ran, so the part's schedules ran on Bevy's multi-threaded executor again; the host now makes them single-threaded after each install, as T312 meant, and strips `--perf <dir>` before a part parses its arguments |
| `510bae9f` | `visual::env`: about 20 environment switches read per tick or frame are read once and kept |
| `e9d99a99` | Motion evaluation decoded about 20 tables of the motion on every call; an `EvalPlan` per motion decodes them once |
| `1fd527dc` | The effect VM borrows its program and part lists instead of copying them per instance per tick |
| `5f3e9f5d` | The HUD canvas keeps its GPU buffers and rewrites them; glow bind groups are cached by their inputs |
| `2c789259` | Collision: polygon corners and found lists on the stack (`Few<T, N>`), gather lists pooled; enemy scripts: thread names on the stack, children run in place |
| `cb43d1a5` | The closed camp menu no longer builds all its pages' inputs every tick (`camp_inputs`) |
| `75f939b6` | Sora's `present` reuses its bone/joint/chain buffers; HUD and log records built only when a log is open; mesh writes at exact length; reverb wraps without `%` per sample |
| `714c85b1` | Load time: library lookups by hashed name; `03system.bin` read once per area open (was 4×); font archives read once |
| `d1ec40dd`, `82d05221` | Readability: `parse_room_options` and `camera_tick` leave `prepare_with` and `simulate` |
| `2b08e561`, `b5dda8b7`, `dc389f98`, `7fb8810b` | HUD frame lists pre-sized; OMD/shape records on the stack; one name lookup map in the shared index records; world map present and mesh uploads without per-part allocations; spell effects' pose snapshot only while effects run |
| `78dca1ab`, `90ef9263` → reverted (`fea0f740`, `ef5a9af2`) → reapplied (`4c04734e`, `718b6aa9`) | GPU skinning of Sora's Keyblades and of the world map's actors (see GPU skinning) |
| `dfb50105` | Test room: a capture records its size (a minimized window captures as 1×1) |
| `685a3a4d` | GPU skinning: Donald's and Goofy's weapons (a weapon root under the member, hand × bone; Goofy's thrown shield placed as its vertices were) |
| `602f7fb7` | GPU skinning: summons |
| `95a4efe4` | GPU skinning: the camp menu models (Sora, the members' baked walks as bone matrices) and the game-over Sora |
| `7bc07610` | GPU skinning: townspeople, their motions baked as bone matrices (124 → 36 MiB of baked frames in the Twilight Town tour) |
| `fc0dfdeb` | **Visible change:** the world map's first tick also waits until no render pipeline is still compiling, holding the loading screen, for at most 5 s |
| `f1e57dd4` | Readability: `simulate`'s 588-line command deck step becomes `command_menu` (1,636 → 1,071 lines) |
| `f7065cbe` | Readability: `prepare_with`'s three parallel 25-way tour chains become `ScheduledTour` |
| `8b01ce96` | Readability: `load`'s HUD, forms' texts and party load become `load_hud`, `menu_forms`, `start_party_load`, `finish_party_load` (1,262 → 952 lines) |

No game rule, camera, sound, control or timing code changed; original-address notes moved with their routines.

## GPU skinning

**The black frames that led to the first revert were not caused by it.** They were 1×1 transparent screenshots of a
minimized window: a build without GPU skinning gave exactly as many such captures (20 for 20 seconds) when its
window was minimized during a run and normal ones once restored, and an unskinned base build had them too. The
reverts were reapplied, and the room's capture record now carries the image size.

Moved to the GPU, each in its own commit and each against `KH2RW_CPU_SKIN=1` on the same exe:

| Models | Where pixels moved |
|---|---|
| Sora's Keyblades, Donald's and Goofy's weapons (Goofy's thrown shield included) | Rounding only: 18 px along Donald's staff in one capture; the shield in flight in the same place |
| World map actors | Rounding only; one first frame was missing the island and sky under heavy load (shader compiles; see the hold) |
| Summons | None beyond timing (Peter Pan and the others drawn alike) |
| Camp menu models, game-over Sora | Game-over list identical; camp frames at most 4 px |
| Townspeople | None on the townspeople; the NPC tour's differences are Sora's shadow, which T614 draws only for GPU-skinned models (so `KH2RW_CPU_SKIN=1` runs lack it) |

Across a whole test-room run against `main`, the captures that differ beyond the frames two `main` runs also differ
in (05, 07, 08, 10, 73, 93) differ by 1 or 2 pixels. Weapons and summons are spawned without the model's shadow
caster, as the CPU path's `spawn_model` leaves them. The cheaper path for townspeople (the bone matrices of each
tick baked instead of skinned vertices) is a memory gain, not a frame-time one: Station Plaza changes about 8 meshes
a frame in all.

## The world map's loading-screen hold (visible change)

Bevy compiles pipelines off the frame, and a mesh without its pipeline is not drawn; the world map started once frames settled, so its island and sky could come in after the fade (both skinning paths: 10 pipelines on the CPU path, 12 on the GPU path at the map's first frames, about 0.3 s on a quiet PC; on a loaded PC seconds, and frame 00 of an unattended run was missing them in about 1 of 4 runs while builds ran beside it). The first tick now also waits until no pipeline is waiting (`visual::pipelines`), with the loading screen held (its heart after a second), for at most 5 s.

Measured: the wait ends 0.65 to 2.2 s after the map's first frame quiet and 0.9 to 1.3 s under CPU load (one quiet run held to frame 97, past the old 90-frame cap); every run's frame 00 had the whole scene. The pop-in could not be forced on demand afterwards (nine runs without the hold, under busy loops or a build, were all whole), so the fix is verified by its mechanism and the logged waits, not by a before/after pair of broken and whole frames.

## Measurements

Final figures: `main` `d3937e2d` (with the perf-record patch) against the branch head, alternating, three runs per
mode (five for the launcher), median and range. Allocations are exact; CPU moves 10 to 20% between runs.

| Mode | Allocations / frame | MiB / frame | Process CPU s, median (range) | Peak private MiB |
|---|---|---|---|---|
| Launcher (process start → first frame) | — | — | 1,102 ms (1,011–3,532) → 1,008 ms (988–1,453) | — |
| Title | 891 → 888 | 0.96 → 0.97 | 9.4 (9.4–11.3) → 10.2 (9.9–11.8) | 927–963 → 921–1,024 |
| World map | 11,580–12,535 → 3,843–4,024 | 9.1–9.8 → 2.4–2.5 | **23.3 (22.9–27.8) → 19.5 (18.8–20.9)** | 2,057–2,258 → 2,061–2,251 |
| Party battle | 5,964–6,000 → 4,226–4,390 | 3.6 → 2.7–3.0 | 31.4 (30.5–33.1) → 29.6 (27.1–31.0) | 1,426–1,457 → 1,365–1,455 |
| Test room autoplay | 2,792 → 2,472 | 1.60 → 1.29 | 62.6 (59.0–66.9) → 71.9 (64.1–74.1)* | 1,125–1,145 → 1,153–1,169 |
| Twilight Town tour | 3,178–3,224 → 2,860–2,902 | 1.77 → 1.42–1.48 | 80.5 (73.0–81.3) → 80.4 (68.4–82.7) | 1,346–1,381 → 1,266–1,304 |

Heap peak in the Twilight Town tour: 600–631 → 520–542 MiB (the townspeople's baked frames).

\* The room's CPU gap is run-to-run spread, not a cost of the branch: three alternating runs of the head with GPU and
CPU skinning gave 63.8/72.4/72.5 against 61.1/74.0/72.8 s, the same, and the room's runs range 59 to 74 s on this
PC. Only the world map's CPU gain (−16%, the ranges apart) stands above the noise; the battle's is inside it.

Earlier pairs on the T604 base (loaded PC, same method otherwise): magic tour 2,216 → 1,974 allocations a frame,
Drive tour 4,192 → 3,536, Gummi flight 1,211 → 1,208, event 5,985 → 5,720.

## Checks

| Check | Verdict |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS: 1,740 passed, 0 failed (a first run under load stopped at the real-time `frame_limit` test; rerun quiet, all pass) |
| `cargo build --locked` | PASS |
| `cargo clippy --workspace --features main/skate3 --all-targets --locked -- -D warnings` | PASS |
| `cargo test --workspace --features main/skate3 --locked` | PASS: 1,762 passed, 0 failed |
| Hand splits, each against the build before it | PASS: room 142/148 and 143/148 captures identical, magic 177/180, and the summon, NPC, game-over tours end on the same ticks with the same captures; unmatched records only of the timing kinds |
| Test room, `main` against head | PASS: unmatched records only `pose_jump`, `pose_switch`, `capture` (the new `size` field), `enemy`; the differing captures are the frames two `main` runs differ in, the rest 1–2 px |
| Twilight Town, party battle | PASS: the same spread as two `main` runs (the battle's two timing-driven outcomes; one head/main pair 8 of 10 captures identical) |

## Not measured

- Cold start: it needs the Windows file cache flushed (an administrator's standby-list purge); not available here.
- Skate 3: the mode needs the player's input; its crates pass clippy and tests.

## Not split, and why

`party_room::tick` (833 of its lines are one loop over the members), `enemy_battle_hits::tick` (878, one loop over
the actors), `room_enemy::combat_tick`, `drive_fx::tick`, `character_kit::load_kit`'s clip builder and
`prepare_with`'s `Game` literal: their steps read and write 14 to 20 of the destructured `Game` fields and the loop's
locals, so a named step would need a context struct of that many borrows, which reads no better than the block.
Tried for the members' cast step (19 inputs) and dropped.

## Uncertainty

- **Behaviour findings, not changed:** `main/src/cutscene/fx.rs` steps running effects in `HashMap` order with one
  shared RNG (which effect gets which random numbers changes between runs when two run at once). T614 draws
  character shadows only for GPU-skinned models, so `KH2RW_CPU_SKIN=1` runs have no shadow.
- The world map hold is verified by its mechanism and waits, not by a forced before/after pop-in.
- CPU figures other than the world map's are inside the run-to-run spread.
- Twilight Town and the battle have the widest run-to-run spread; their parity rests on that spread.

## Verdict

PASS for the readability splits (file and hand), the restored perf record, the single-threaded part schedules, the
speed and load-time changes, GPU skinning of the Keyblades, the party's weapons, the world map's actors, summons,
menu models and townspeople, and the world map's loading-screen hold. NOT RUN: cold start, Skate 3. The branch is
ready to merge on burba's word.

## Next

- Engine-side render cost (Bevy's pipeline, about 3.8 ms a frame): bindless materials (open since T316).
- Load time: model bytes are parsed four to six times per model at load; voices decode one after another.
- The same pipeline hold for other parts' first frames, if a pop-in shows there.

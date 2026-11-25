# T767 — Code review fixes, version 1.0, Skate 3 removed

Owner Claude, 2026-11-24. Ask (owner, in the project thread): "fix all of the issues in the report, make sure game
is 1.0 version in codebase, and completely get rid of the skate 3 stuff in the rewrite, as if it was never there".
The report is the private 2026-11-25 code quality review (ignored `.local` folder; not in Git). Gate: none advanced;
restructuring only, rewrite design. Prerequisites: T650, T766. Build identity: local `main`, Rust 1.99.0.

Rule for every step: the game behaves as before. Steps that touch gameplay are compared with an unattended run before
and after (the T650 method); a step that cannot be shown neutral is stopped and reported, not guessed.

Other people's uncommitted edits were in the folder while this ran (the owner and another tool). They were left
alone; where a file this task had to change also held their edits, only this task's lines were committed (the index
was written from `HEAD` plus this task's change), and their edits stay uncommitted in the working tree.

## Stage 1: Skate 3 removed

Removed: the three crates under `source/extras/` (the disc reader, `skate-disc` and `skate-sim`) and the folder; the
`skate3` feature and every path behind it; `main::skate` (the J-key mode, the `Skate` resource `simulate` read, the
vgmstream download and the disc cache), `skate_hud.rs`/`.wgsl`, `skate_rig.rs`, `test_room/skate_view.rs`
(`SkatePlugins`, the board models, the ride's tick, camera and presentation); the launcher's quick start step "Locate
Skate 3", the Settings rows "Skate 3 physics" and "Stop using Skate 3", the tests screen's "Skate 3 ISO" row, the disc
browser and file picker, the ISO drop, and the `skate3_iso` setting; the J row of the controls guide and the debug
menu's Help; the workspace members, the comment about default members, the dev profiles and the `Cargo.lock` entries;
the build scripts' `-Skate3`/`--no-skate3` flags; the CI clippy/test steps with the feature; README, ARCHITECTURE,
CONTRIBUTING, AGENTS, CREDITS, the PR template, `.gitignore` and the guides (`docs/LINUX.md`, `docs/ANDROID.md`,
`docs/controls.md`, `docs/folder-guide.md`, `docs/release/provenance.md`, `tools/README.md`).

Kept, because they are the original game or serve it:

- KH2's own skateboard: `game/player/src/skateboard.rs`, `test_room/skateboard_room.rs`, the minigame crate, the
  Twilight Town skaters (`npcs.rs` `n_ex740_skate_r`), the trap names in `enemy/src/trap_table.rs`.
- The equipped Keyblade's model lookup (`keyblade_board::Keyblades`, now `keyblade_model.rs`): Drive forms and the
  room's Keyblade attack spheres use it. Its board-only code (`deck_transform` and its constants) is gone.
- `SoraRig` (now in `room_spawn.rs`) without the rider retarget: the game-over and menu poses use its skinning.
- `audio::Stream`/`set_stream`: cutscenes play through it.

The quick start is now two steps (folder, preload); finishing the preload step ends it as the Skate 3 step's Skip
did. `QUICK_START` stays 2, so someone who finished it is not asked again. An old settings file that still has
`skate3_iso` loads: the field is ignored (serde without `deny_unknown_fields`).

Left as history (not instructions): the task records, the published changelog sections, the perf measurement records
(`docs/perf/baseline.md`, `docs/perf/results.md` name the builds they measured), the reorganization log
(`docs/repo-reorganization-plan.md`), the research reference lists (`docs/research/references.md`,
`docs/research/tool-compatibility.md`) and the provenance line saying no Skate 3 code is copied.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main --all-targets` | PASS, no warnings |
| `cargo build -p main --bin KH2RW --locked` (dev) | PASS |
| Tours / tests | NOT RUN for this stage: the mode only ran after J was pressed, so the field's frames are unchanged |

## Stage 2: version 1.0

`[workspace.package] version` is `1.0.0` (was 0.1.2), so every crate, `Cargo.lock`'s workspace entries and the
Android APK's version name (read from `Cargo.toml` by `tools/Build-Android.ps1`; code 10000) say 1.0. No launcher,
title or settings screen prints the version, and no tracked guide states it. Dependency versions are unchanged. The
local, Git-ignored changelog (`changelog/CHANGELOG-0.1.6.md`) is titled `# 1.0`, and `CHANGELOG.md` names 1.0 as the
next update.

| Check | Result |
| --- | --- |
| `cargo build -p main --bin KH2RW --locked` (dev) | PASS (`main v1.0.0`) |

## Stage 3: cheap fixes

- **Explicit imports (report item 4), `5ef9401d`:** 89 `test_room` files and `party_room`'s four parts drop
  `use super::*` for imports from each item's own module (a script removed the glob, read the compiler's unresolved
  names and imported each from where `test_room.rs` had it; Bevy's prelude stays a glob where a file uses it). Not
  done in `move_runner.rs`, `room_enemy.rs`, `room_simulate.rs`, `room_camera.rs`: they held other people's
  uncommitted edits. Until they are converted, `test_room.rs` keeps its prelude re-exports.
- **One byte reader, one MD5, one log writer (item 8), `c6ead265`:** `data::bytes` (little-endian reads at an offset;
  `None`, or an `InvalidData` error through `or_invalid`, past the end; nothing panics). The `u16_at`/`u32_at`/...
  helpers of 17 `data` modules and `visual::radar` now call it; the four that panicked on short input
  (`zip_archive`, `world_map`, `journal_table`, `sprite_sequence`) read 0 instead, where every caller had already
  checked the length. One MD5: `data::name_hash` and `data::path_lookup` use the save crate's (the save crate has no
  dependencies, so `data` gained it as one). `main::event_log`: one JSON-lines writer for the room's, title's,
  viewers', `room_scene`'s, party room's and prize room's logs: one write per record, a failed write counted, never a
  panic. `enemy_battle_hits`' own helper is left (other people's edits).
- **Docs (item 10):** `test_room.rs` and `ARCHITECTURE.md` say the field is the game. `test_room` is **not renamed**:
  the separate Mythril Studio repository imports `kh2rw::test_room` 13 times, and the program and folder names
  (`room`, `.local/test-room`) and the history use it, so it is not one clean rename.
- **By area:** the 13 systems with 10 or more parameters take a `#[derive(SystemParam)]` struct, destructured on the
  first line so the bodies are unchanged (`camp_tick`, `debug_menu::tick`, `drive_room::present`, `setup`,
  `area_transition`, `room_present::{finish, present}`, `compose_2d`, `enemy_gallery::service`, `mickey::present`,
  `pooh_room::present`, `shop_points`, the launcher's `update`); seven 10+ parameter functions that are not systems
  were left. Every unnamed chain of `room_systems` carries a `RoomSet` name (`Field`, `SoraMove`, `FieldObjects`,
  `AreaUpdate`, `EnemyService`, `ObjectPresent`, `Draw`, `PartyPresent`, `MenuModels`, `MenuPresent`,
  `GameSettings`); only `.in_set` was added, so the order is the chains'. `audio/src/memory.rs`' four extern blocks
  have SAFETY notes. `model_inspector.rs` logs and skips a bad mesh, binding, camera, window or capture instead of
  `unwrap`/`expect`/`panic!`.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p data -p save -p audio -p visual -p main --all-targets` | PASS, no warnings |
| `cargo test -p data --lib` | PASS, 10 tests |

## Stage 4: medium fixes

- **Process-wide state into room resources (item 3):** `59f01220` the skateboard's eight statics are fields of its
  `Boards` resource; `593a3b0b` the 100 Acre Wood games' four are `pooh_room::PoohLink`; `22a06fe9` five of the
  minigames' eight are `minigame_room::MinigameLink`. Resources go with the room's part, so a quit to the title
  leaves none behind. Left: `COURSE_CAMERA`, `COURSE_POINTS`, `VEHICLE_VOLUMES` (read in `enemy_battle.rs` and
  `enemy_battle_hits.rs`, which held other people's edits); `host.rs`' statics (the channel between parts, which has
  to outlive each part); `touch_controls` `SAFE`/`DEVICE` (written from Android's input callbacks, outside Bevy);
  `touch_settings` (shared by the launcher and the game); the visual crate's `mesh_upload`, `actor_shadow`,
  `refraction` and `effect::lens` statics (channels between the render world and the main world; moving them needs
  extract and read-back plumbing whose effect on drawing has to be measured first); `area_fog` (other people's edits).
- **Effect players (item 6), `162c5d9b`:** the helpers the four had copied (`layer_rank` four times, the scene-to-
  effect flip twice, `unit_axes` twice) are `main::fx_host`. The models, batches, image cache and present were not
  merged into one host: the four differ in their state and binding, and that merge needs its own capture comparison
  per player.
- **Collision locks (item 9), `646b4c42`:** `MapWorld` keeps its `Mutex`es (the player crate's `World` trait reaches
  them through `&self`, and room resources must be `Sync`; the player crate held other people's edits), but its 19
  `lock().expect(..)` calls go through one helper that recovers a poisoned lock instead of panicking every frame.
  `NEXT_COLLIDER` stays process-wide so collider ids stay unique across areas.
- **Tours (item 2): not done.** The tour flags are not mutually exclusive (`--party-anim-tour` and `--party-hit-tour`
  set `magic_tour` too, `--place-tour` sets the outfit tour), so one enum is a redesign rather than a replacement,
  and `simulate`, `enemy_battle_hits`, `room_enemy` and `room_camera`, where most branches are, held other people's
  edits.
- **Data readers' direct slicing: partly.** The shared reader is in place; the 305 direct `[a..b]` slices and
  `try_into().unwrap()` sites were not each converted. A sample (`bar`, `objentry`, `ptya`) reads constant offsets
  inside fixed-size chunks after a length check, which cannot panic; the rest are not audited.

### How stages 3 and 4 were checked

Release builds of each commit were made from `git archive` exports in a private folder outside the checkout (no
worktree, no branch; so other people's uncommitted edits were not in them), into one separate target folder. The
unattended runs: the arena autoplay (`test-room-arena-07.json`, 148 captures, 9,400 ticks), the board tour
(`KH2RW_BOARD_TOUR`, tt03), both 100 Acre Wood games (`KH2RW_POOH_TOUR`, po08 and po07), the escape (al14) and the
final ride (`KH2RW_RIDE_TOUR`, eh22). Records were matched as a multiset; captures byte for byte.

| Comparison | Result |
| --- | --- |
| Base `5d784be6` against itself, three arena runs | 131 to 144 of 148 captures identical; unmatched records only `pose_jump`, `pose_switch`, `frame_stats`, `hitch`, `census` (seconds), `music_decoded` (decode time), `enemy` (`blade_groups` HashMap order), `slot_sound_fade`, `sound_moved`; capture ticks themselves move by a tick between runs |
| Base against `5ef9401d`, `c6ead265`, `162c5d9b` (all of stages 3 and 4 but the lock helper), arena | PASS: unmatched records of the same kinds only; every hit, action, item and menu record matches. 123 to 130 captures identical; each differing one was taken a tick or two later or earlier (the capture record's tick), and a second `162c5d9b` run took four of them on the base's ticks |
| Base against `59f01220` and `646b4c42`, board, po08, po07, al14 | PASS: every `skateboard_*`, `balloon_bounce_*`, `hunny_slider_*` and escape record matches; the rest differ only in the tick an asynchronous load finished (`keyblade_kit`, `outfit_on`, `bgm_start`) and what follows from it, as two base runs of po07 also do |
| eh22 ride | The base build crashed once ("memory allocation of 8858370064 bytes failed") after the room was ready; the head build's run did not. Not caused by this task (it is the base); not investigated |
| `646b4c42` (lock helper) | Compiled and clippy only: it changes only what happens after a panic inside a lock |

Runs under load are not used: one head run at 34 fps (a build ran beside it) differed in 37 captures for that reason.

## Stage 5: big refactors — not done

Not started, for these reasons; each stays open:

- **Split `Game` (item 1):** 141 of its 290 fields are read in files that held other people's uncommitted edits
  (`room_simulate`, `enemy_battle`, `enemy_battle_hits`, `room_enemy`, `move_runner`, `room_camera`,
  `world_map/effects`, `mods`). Even the self-contained groups go through them: the treasure notices, for example,
  are written by `boss::requests` (called from `enemy_battle`) and `prize_room::tick` (called from `simulate`).
- **The 1,000-line functions (item 5):** `enemy_battle_hits::tick`, `room_simulate::simulate` and
  `room_enemy::combat_tick` are in those files. The others (`prepare_with`, `party_room::tick`, `room_load::load`,
  `load_kit`, `drive_fx::tick`, `world_map/launch::prepare`, `magic::tick`) each need their own phase split and run
  comparison; none was split here.
- **Typed scene requests (item 7), the launcher's `update`/`act`, the title's `tick`, the thread spawns:** not
  started. Moving 27 `thread::spawn` calls onto Bevy's task pool changes how many run at once, which is a timing
  change to measure, not a restructuring.
- **Research probes out of the default members:** not done: the reorganization plan records the owner's decision
  D-5 to leave the probes where they are (`docs/repo-reorganization-plan.md`).

## Stage 6: build and run

`build.bat` (no Skate 3 flag any more) built the release launcher in 3 min 45 s from the working tree (which also held
other people's uncommitted edits); `target\release` holds only `KH2RW Launcher.exe` (1.0.0). Started plainly, it
reached its first frame (launcher decoded in 252 ms, menu sounds loaded) and was closed. Started as
`KH2RW Launcher.exe room ... area-tt05-01.json --frames 400`, it loaded the Twilight Town room ("Test room ready"),
ran its 400 frames and exited with 0.

Verdict: stages 1 to 3 PASS; stage 4 PARTIAL (what was done is PASS against the base runs); stage 5 NOT RUN.
Next task: the items left open above, starting with the four `test_room` files still on `use super::*` and the
three minigame statics, once the files holding other people's edits are committed.

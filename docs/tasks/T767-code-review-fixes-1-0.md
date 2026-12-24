# T767 — Code review fixes, version 1.0, Skate 3 removed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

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

## Second run (2026-11-25): after the owner's "you can commit them and then keep working"

The other uncommitted edits in the folder (the Creator Kit and move runner work) were committed as they were, at the
owner's request: `918ed83d` (fmt and clippy clean, nothing untracked). Then, on local main (the issues pass landed in
between as `bbb5f061`; this run continued on it):

| Commit | What |
| --- | --- |
| `6e8eb77a` | The last four `test_room` files (`move_runner`, `room_enemy`, `room_simulate`, `room_camera`) name their imports; `test_room.rs` drops its Bevy/std/data/player/visual prelude re-exports and keeps `AddFogged`/`FogMaterial`, which Mythril Studio imports from it |
| `f8908e7d` | The vehicle's shots are a `MinigameLink` field the enemy pass takes; `COURSE_CAMERA`/`COURSE_POINTS` stay statics (the enemy scripts' host reads them from 19 places) but a room's Startup clears them |
| `716031ce` | The 22 `*_tour` flags are one `Tours` struct (`game.tours.magic`, ...). Flags, not one enum: tours nest (the party tours inside the magic tour, the place tour inside the outfit tour) |
| `06d10d77`, `de52c6c4`, `575b171d` | `tour_input.rs`: the tours' presses, setup and spells/items leave `simulate`; `simulate` asks once and takes the pad's input where no tour drives it. The autoplay's menu ticks are named (`AUTOPLAY_MENU_UP` 7690, `AUTOPLAY_MENU_DOWN` 980) |
| `c4e4787c` | One effect model draw (`fx_host::model`, with `BatchKey`, `Batch`, `ParsedModel`) for the four effect players; each keeps a thin `model()` with its own maps and label |
| `c2d4f98a` | `MapWorld`'s floor normal and riding state are atomics (no lock per query); the collider list keeps its `Mutex` (a `Vec` changed in place) |
| `2f235c25` | The TEXA default frame read goes through `data::bytes` |
| `be221492` | `Game`: 70 more fields move into eight groups (`treasure`, `vibrations`, `pose_display`, `summon_asks`, `mickey_state`, `mission_state`, `sound_state`, `menu_asks`); with `tours`, 92 of 290 fields are grouped (the commit message says 94) |
| `459d63a6`, `9192950c`, `e9a5257c`, `4b8bdccf` | `prepare_with` (1,295 lines) gives `talk_setup`, `effects_setup`, `enemy_setup`, `first_room_sound`, `drive_setup` and `area_setup` their own functions (about 990 lines left) |
| `8085d562`, `0c50b62c` | `load_kit`'s threaded clip evaluation is `build_all`; `load`'s ability rules are `ability_source` |
| `e43c61d9` | The world map's options are a typed `MapOptions` read by `parse_map_options`; `prepare` takes the struct |
| `ed482469` | `drive_fx::tick`'s effect ends are `end_effects` |
| `4e667a9d`, `42214fac` | `enemy_battle_hits::tick`: `sora_volumes`, `push_other_volumes` and `apply_pulls` |

Checks: `cargo fmt --all --check` and `cargo clippy -p main --all-targets` clean after every commit; no tests run
(none cover these refactors, per the project's short-run rule). Release builds of `git archive` exports, runs as
before (arena autoplay, board, po08, po07, al14):

| Comparison | Result |
| --- | --- |
| `918ed83d` (the committed Creator Kit work) against `c4e4787c` | PASS: 145 of 148 captures identical; every game record matches |
| `c4e4787c` against `be221492` | PASS: 146 of 148 identical; every game record matches |
| `bbb5f061` against `ed482469` | PASS: every game record matches; 126 of 148 captures identical, 20 of the 22 others taken a tick or so apart (capture ticks follow frame timing), the other two the frames two runs of one build also differ in |
| `bbb5f061` against `42214fac` (the last commit) | PASS: every hit, action, item, menu and minigame record matches. One Sora voice line at tick 7751 was refused in the head run (`voice_request` taken false): the voice slot frees when the mixer says the last line finished, which follows the audio thread, not the tick; the sound keys after it shift by one. 132 of 148 captures identical: 12 taken a tick apart, the camp Party screen's three (Donald's and Goofy's idle runs on real time) and one the base runs also differ in |

Minigame tours in every pair: the minigame records match; the 100 Acre Wood runs differ only in when an asynchronous
load finished and what follows from it (stance switches, bounce motion records), as two runs of one build do.

Still open: typed scene requests between parts (item 7: `host::Request` stays a program name and arguments; only the
world map's options got a typed struct), the rest of `Game`'s 198 ungrouped fields, the remaining long functions
(`simulate`, `party_room::tick`, `combat_tick`, `magic::tick` and the long loops of `enemy_battle_hits::tick` and
`drive_fx::tick`, whose state is shared across their whole bodies), the launcher's `update`/`act` and the title's
`tick`, the thread pool, the render-world statics, an audit of the data readers' remaining direct slices (those
sampled are bounds-checked), environment variables read into one typed config, and the eh22 out-of-memory crash
seen once on the base build.

`build.bat` again at the end: `target\release` holds only `KH2RW Launcher.exe` (1.0.0, built from `42214fac` plus this
record). Started plainly it reached its first frame (decoded in 242 ms); started as `room ... area-tt05-01.json
--frames 400` it loaded the Twilight Town room ("Test room ready") and exited with 0. The export folders and builds
used for the comparisons (`%USERPROFILE%\kh2-t767-out`) were deleted afterwards.

Verdict for this run: the refactors listed above PASS against the run comparisons; the items listed as still open
are NOT RUN. Next task: typed scene requests and the rest of the `Game` groups, then the long loops.

## Third run (2026-11-25): long functions, `Game` groups, scene options, title and launcher

Pure refactors on local `main` after `5a52aef9`, one step per commit:

| Commits | Change |
| --- | --- |
| `dd893172`, `dc05a265`, `9c27813a`, `b89c44f9`, `b401d61c`, `cb2b1bb8`, `b5155e2a`, `d0acb413`, `a732b478` | `simulate` in named steps: `field_presses` (input locks and stick, `FieldPresses`), `lock_on`, `shortcut_command`, `magic_lock_on`, `issue_commands`, `sora_step`, `sora_own_step`, `after_sora_step`, `field_after_step` (1,014 lines at `5a52aef9` to 367; 1,106 in the review) |
| `24c1101f`, `ce63fff1`, `be54fbd9`, `cb1b67c9`, `cc80750c` | `room_load::load`: `start_background`, `room_banks`, `magic_names`, `second_deck_tables`, `area_talk`, `game_over_source`, `actor_and_weapon` |
| `b796ef3d`, `5b827c6f`, `313c39df` | `Game`: fourteen more groups (`input_queues`, `target_state`, `fx_state`, `hit_state`, `party_state`, `body_display`, `unattended`, `sound_requests`, `screen_state`, `world_signals`, `actor_state`, `limits`, `battle_rules`, `sora_record`); 23 groups now hold about 250 fields, and 42 stay at the top (the subsystems themselves: `sora`, `party`, `drive`, `magic`, `enemy`, `save`, `world`, ...) |
| `20decfcd`, `87d1cbbb` | Every `KH2RW_*` read of the `.ok()` / `is_some()` / `is_none()` kind in `main` and `visual` goes through `visual::env`'s read-once cache (81 reads) |
| `96ef22ed` | `parse_room_options` fills `RoomOptions` (now with `RoomOptions::defaults`) through four readers by area: `run_option`, `start_option`, `soak_option`, `tour_option`; the parse loop is 20 lines |
| `2edefdf2` | The title's `tick` (489 lines) in steps: `apply_gains`, `read_input`, `layouts_and_draw`, `music`, `start_title`, `new_game_dialog`, `theater_frame`, `file_menu_frame`, `title_events` (99 lines left) |
| `143adc8f` | The launcher's `update` (378 lines) in steps: `boot`, `dropped_files`, `background_work`, `list_input` (90 left; `act` is 149). The window and `WinitSettings` are passed as `Mut`/`ResMut`, so change detection fires only on a write, as before |
| `c87fb519` | The last local little-endian helpers call `data::bytes` (`mixdata`, `motion`, `motion_eval`, `gummi_table` keep their panics on a short read; `balloon_bounce` and `drive_room` keep their `None`) |

Not done, and why:

- **Long functions still over ~300 lines:** `party_room::tick` (1,105), `enemy_battle_hits::tick` (1,051; its per-actor
  loop), `prepare_with` (1,034, most of it the `Game` literal), `load_kit` (921), `combat_tick`, `drive_fx::tick`,
  `magic::tick`, the world map's `prepare` and `load` (757). Their loop bodies share dozens of locals that later
  steps read back; splitting further means context structs carried through each loop, a redesign rather than a move.
- **Typed scene requests (`host::Request`):** left as program name plus arguments. `prepare` runs on worker threads
  ahead of the hand-over (`host` prefetch, `world_landing`'s decode ahead), and the parsers read files while they parse
  (`--load-image` reads the save image). Typed requests built by the senders would move those reads, and the errors
  they raise, to the sending part. The receiving side is now typed (`RoomOptions`, `MapOptions`).
- **One typed settings struct for the switches:** not made. The cache already reads each switch once per process; the
  direct reads left (`if let Ok(v) = std::env::var(..)`, `match`) run once at setup or in the research binaries.
- **Globals to resources / reset on `host::leave`:** not moved. `leave` runs while the next part may already be
  prepared on a worker thread, and option parsing sets the tour switches (`magic_tour`, `BOSS_FIGHT`) for the part
  being prepared, so a reset there would clear the next part's settings. The host channels and render-world statics
  cross threads or sub-apps by design.
- **Thread pool:** the 44 `std::thread::spawn` calls stay. Moving them to Bevy's task pools changes when loads finish
  relative to frames, which the run comparisons would show as behaviour, not a refactor.

Checks: `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` on the touched crates after every commit
(`dd893172` went in with two clippy findings, fixed in `dc05a265`); no tests run, per the short-run rule. Release builds
of `git archive` exports, the same runs as before:

| Comparison | Result |
| --- | --- |
| `5a52aef9` against `a732b478` (the `simulate` steps) | PASS: every game record matches in all five runs; 146 of 148 captures identical, one a tick apart, one the frame base runs also differ in |
| `5a52aef9` against `313c39df` (the `load` steps and `Game` groups) | PASS: every game record matches; 143 identical, 3 a tick apart, 2 differing at the same tick: the known frame and one with Donald's pose a little apart, identical on a second run of the same build (144 identical) |
| `5a52aef9` against `87d1cbbb` (everything above) | PASS: every game record matches in all five runs; 146 of 148 captures identical, the known frame and one with no pixel more than 16 levels apart |
| Title runs, `5a52aef9` against `87d1cbbb`: `--autoplay`, `--autoplay-files`, `--autoplay-theater` | PASS: 17, 6 and 6 captures all identical; every record matches except the background music decode's arrival tick and, in one run, the exit tick one later, which follow the decode thread |

The launcher change has no unattended run. It was checked by building and by the start below.

`build.bat` at the end: built `KH2RW Launcher.exe` (1.0.0, from `87d1cbbb`); old `lib*.rlib`/`.d` leftovers from
earlier builds in `target\release` (one was `libskate_source`) were removed, so the folder holds the launcher, its
`.d` and `.pdb`. Started as `room ... area-tt05-01.json --frames 400`, it loaded the Twilight Town room ("Test room
ready") and exited with 0. The comparison exports and builds (`%USERPROFILE%\kh2-t767-out`) were deleted.

Verdict for this run: the refactors above PASS against the run comparisons; the items under "Not done" are NOT RUN.
The eh22 out-of-memory crash was not looked at, as asked. Next task: context structs for the long per-actor loops
(`party_room::tick`, `enemy_battle_hits::tick`), if wanted.

## Fourth run (2026-11-25): the long functions, with context structs

The coordinator's last round, from `ab328424`: the functions the report's item 5 names, one commit each. Each moves
phases of the function into named functions that share a small context struct declared beside it (shared fields
borrowed, or copied when they are plain values). The moved code keeps its text and order; where a phase was the tail
of a loop, its `continue`s became `return`s.

| Function | Lines before | After | Commit | How |
| --- | --- | --- | --- | --- |
| `party_room::tick` | 1,105 | 320 | `28cd6b2a` | `MemberView` (the tick's reads); `member_act`, `member_step`, `member_weapon_and_voices`, `member_items_and_acts`, `member_bash_volumes`, `member_cast`, `member_claws_and_windows`, `member_weapon_hits`, `items_due` |
| `enemy_battle_hits::tick` | 1,051 | 218 | `c0d73137` | `Hits` (the tick's reads and the game state the per-actor loop changes) and `ActorRef` (the actor's id, place and error beside its battle); `actor_aim_and_prizes`, `outgoing_contact`, `actor_takes_hit`, `script_objects_take_hits`, `sora_attack_candidates`, `attack_contacts`, `party_takes_attacks`, `sora_takes_hit` |
| `room_enemy::combat_tick` | 918 | 329 | `d6f084f2` | `CombatView`; `weapon_volumes`, `spell_volumes`, `enemy_takes_hit`, `claws_on_sora`, `clash_lands`, `sora_takes_claw`; the hit tuples are named aliases |
| `room_launch::prepare_with` | 1,034 | 646 | `5c33fc08` | `RoomPart` (what the part goes in with) and `install_room` in place of the part's closure; 20 of `Game`'s group literals in `start_<group>` functions; `start_member`, `start_camp` |
| `character_kit::load_kit` | 921 | 710 | `76dc302b` | `ClipBuild`; the clip build closure is `build_clip` |
| `drive_fx::tick` | 749 | 279 | `1fdd90ad` | `FrameView`; `start_requests`, `draw_running`, `prize_points`. The `Game`, `DriveFx` and area resources are passed as `ResMut`, so change detection fires on a write only, as before |
| `player::magic::Spell::tick` | 724 | 108 | `57d13a15` | `CastStep` (the tick's and spell's reads, with `release_effect`); `fire_tick`, `blizzard_tick`, `thunder_tick`, `cure_tick`, `magnet_tick`, `reflect_tick` |

Still over 300 lines, and why:

- `prepare_with` (646): most of what is left is the `Game` literal's own fields and the options it reads. The literal
  moves about 25 fields out of the decoded room, some by value and some through `take()`, in the literal's order;
  moving it whole needs a struct of those fields built field by field, which this round did not do. The groups that
  read the decode take the fields they use one by one.
- `load_kit` (710): the collision-shape block assigns eight locals declared before it, and the `Clips` literal reads
  twenty locals and two closures; each would become a function returning a tuple or taking the closures as
  parameters. Left for another pass.
- `combat_tick` (329) and `party_room::tick` (320) are near the mark; most of the rest is the `Game` destructure.

Checks: `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` on `main` (and `player`) after every
function; no tests run, per the short-run rule. Two commits from another session (`cca4a8b4`, `e9bc5ae8`, T820: the
Light Cycle rider's commands) landed between these and are in the head build; none of the runs below enters the
Light Cycle race.

Release builds of `git archive` exports, `ab328424` against `57d13a15` (all seven functions), with the usual runs:

| Run | Result |
| --- | --- |
| Arena autoplay | PASS: all 558 game records match; 143 of 148 captures identical, 3 a tick apart, 2 (frames 5 and 128) differing at the same tick |
| Board, po08, po07, al14 | PASS: every game record matches (144, 180, 51, 76) |
| Arena again, both builds | Frames 5 and 128 differ between two runs of the base build too, and frames 5, 18, 20 and 128 between two runs of the head build: they are run-to-run noise, not the change |

`..\Mythril-Studio` was checked with `cargo check --offline` (its `Cargo.lock` restored afterwards). Everything it
takes from `kh2rw::test_room` still resolves. It does not build for an older reason: `studio/src/builder.rs` builds
an `audio::Clip` without the `bus` field that T804 (`8dec393e`) added before this round.

At the end: the comparison builds (`%USERPROFILE%\kh2-t767-out`) were deleted; `build.bat` built
`KH2RW Launcher.exe` from `57d13a15`; started as `room ... area-tt05-01.json --frames 400` it loaded the Twilight
Town room ("Test room ready") and exited with 0.

Verdict for this round: the seven splits PASS against the run comparisons. `prepare_with` (646) and `load_kit` (710)
are still over 300 lines for the reasons above (NOT RUN as further splits). Next task: the `Game` literal of
`prepare_with` as one built struct, and `load_kit`'s shape block and `Clips` literal, if wanted; Mythril-Studio's
`audio::Clip` call needs the `bus` field (its own repository).

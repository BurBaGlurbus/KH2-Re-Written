# T432 — Enemies appear without a pause

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba through the project coordinator ("enemies spawning in stutter, it should not be doing that because in the original they spawn in like normal, no lag no nothing"). Gate: P30 performance engineering; no gameplay gate moves. Prerequisites: T269, T270, T272 (area enemies, group pop-in), T262 (enemies on their scripts). Build: branch `perf/enemy-spawn-hitch` from local `main` `b4b6640`, package 0.1.2, release `perf-diag` builds for the measurements. Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-spawn-out\` (the builds measured, run logs `b1`, `b2`, `a1`-`a5`, `f8`, `f20`, `bs`, `as`, their `frames.csv` records and captures, `spawn_report.py`, `cmp.py`).

## Run

The unattended enemy tour on two areas with their own enemies (`KH2RW_AREA_ENEMIES=1`, `room ... <config> --enemy-combat-tour <dir> --log <run> --perf <dir>`, 1,800 ticks): Hollow Bastion area 8, battle program 1 (Soldier groups that pop in as Sora is put in each group point's zone, 7 group spawns), and area 20, programs 0/86 (four enemies standing at the start, then 5 group spawns). Spike = a frame over twice the median (16.7 ms). Frames within three ticks of the tour's screenshots are left out. Spawn window = from one tick before a spawn to 12 after.

## Cause

Every enemy was read and decoded on the frame it was made (a temporary timing probe, removed again):
- `Library::open` on each read, 5 to 7 times per enemy and 27 to 60 times per wave: each open hashes and parses the six KH2 indexes and the packages' chunk lists, about 31 ms each.
- The model and motion set (`load_kind`, 105 to 380 ms for a new kind) and every motion's clip (`build_clips`, about 125 ms per enemy, for each enemy of the same kind again).
- `EnemyCombat::load`, the object script, the spawner's and the effects' objentry reads and Sora's targeting record, each reading its files again; and on the next tick a second `EnemyCombat::load` once the script had bound its ENMP row (about 53 ms per enemy).
- The effect containers (PAX) loaded per enemy on its first effect.

Mesh and texture creation at the spawn (`spawn_model`) took 0.1 to 4.6 ms and is unchanged.

## Changes

| Change | Where |
|---|---|
| New `enemy_prepare`: the files, objentry records, kinds, clips, `EnemyCombat` (per ENMP binding, level and difficulty), collision meshes, targeting record and PAX an enemy reads, kept for the bound source. Only the current area's own fighters (and the three shared tables) are kept; anything else (a summoner's call, a made object, the debug gallery and roster) reads as it is made and is not kept, so memory stays one area's worth | `test_room/enemy_prepare.rs` |
| The area's fighters (every objentry its spawn points name) are read ahead: by the area load's worker after it decodes the next area, behind the black screen, and for the room's first area by a worker started on its first frame (`area_enemies::read_ahead`, an `Update` system). Each fighter has its own reader thread | `test_room.rs` (`start_area_job_with`, the `Update` set), `area_enemies.rs` |
| A spawn or AI start waits for a running read-ahead rather than read the same files again | `enemy_gallery::service` |
| `EnemyCombat::load`, `script_payload`, `boss::spawner` and the effect store read through it; `object_meshes` takes the archive's bytes | `enemy_combat.rs`, `enemy_script.rs`, `boss.rs`, `enemy_battle.rs` |
| Script brains share one effect store (the area's fighters' PAX); each brain keeps the others it loads, as before | `enemy_battle.rs` (`ScriptFx`, `FxStore`) |
| The first ENMP binding is a function (`first_binding`) the read-ahead uses too | `enemy_battle.rs` |

What is read and decoded is the same bytes through the same code, so spawn ticks, places and behaviour do not depend on whether it was read ahead.

## Results

Numbers are also in [the results](../perf/results.md#enemy-spawns-t432).

| Run | Build | Worst frame in a spawn window | Spikes in spawn windows | Worst frame in the run | Frames over 33 ms |
|---|---|---|---|---|---|
| hb08, 7 group spawns | before | 1,575 ms (wave of 5 at tick 491); 1,373, 704, 600, 318, 300 ms at the others | 29 | 1,575 ms | 21 |
| | after | 18.8 ms | 0 | 30.0 ms | 0 |
| hb20, 4 standing + 5 group spawns | before | 3,925 ms (the four standing at tick 30); 263 ms | 6 | 3,925 ms | 12 |
| | after | 21.8 ms | 0 | 27.5 ms | 0 |

In a first version of the change the read-ahead started on the area's first tick and read the fighters one after another: the hb20 standing enemies then waited 790 ms for it at tick 30 (73 ms with a reader per fighter). Started on the first frame, with a reader per fighter, it was done in 0.48 s, before tick 30.

## Checks

| Check | Verdict |
|---|---|
| Spawn frames, before against after, hb08 and hb20 (table above) | PASS |
| Spawns: tick, serial, set, place and medals of every `area_enemies_placed` / `area_group_spawn` record, before against after | PASS: identical (hb08 7 of 7, hb20 3 of 3 until the runs part) |
| Behaviour, before against after | PASS with a cause: identical up to the first spawn after a long frame. There the old build turned the enemy's AI on 4 to 26 ticks late (966 → 970 on hb08, 50 → 76 on hb20): the spawn and its AI start are served once a frame, and a 0.3 to 3.9 s frame carried several fixed ticks. After the change every AI starts one tick after its spawn, as at every spawn the old build did not stall on |
| Behaviour, after against after (two runs each, and the final build) | PASS: every enemy action, pose switch, hit, prize, party hit, reaction offer and checkpoint identical (checkpoints compared without the order of a hash map's list) |
| Captures, hb08 before against after | PASS: the seven before tick 966 identical; the three after it identical across the after runs |
| An area change with the read-ahead in the load worker (`--soak` with rooms hb20 and hb08) | PASS for the path: the worker reads during the load (0 fighters there, as the soak's jumps run no battle program), area loads 288/687 ms before and 351/798 ms after, no new spike. Not run with enemies after a door |
| New unit test `only_the_shared_tables_and_the_areas_models_are_kept` | PASS |
| Merged with local `main` `661ad16` (T431's index reader), the same two runs while other sessions compiled | PASS: hb08 behaviour identical to the branch's, worst spawn frame 22.4 ms, no spike at a spawn (64 spikes elsewhere, from tick 1,177 on, while the compiles ran); hb20 worst spawn frame 46.1 ms (tick 55), 4 spikes in spawn windows, the standing enemies' AI started at tick 32, not 31, after a frame that ran no tick and one that ran two |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS (after one `needless_borrow` fix) |
| `cargo test --locked` | PASS: 1,294 passed, 0 failed on the branch; 1,297 after merging `main` |
| `cargo build --locked` | PASS |
| `cargo run -p main --locked -- --frames 180` | PASS |
| Release launcher with Skate 3 (`tools\Build-Launcher.ps1 -Skate3`) on local `main` | see the merge below |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [Host] Reading an area's enemies with the area follows burba's report that the installed game shows no pause; the executable's own enemy loading was not traced for this change.
- An area entered by a door, with enemies that stand at once: the read-ahead runs in the load worker before the area shows, but this was only run with areas that had no fighters.
- A summoner's call and a made object still read on their first use (now from the kept shared tables); none was in the runs.
- The time in the read-ahead is mostly `Library::open`; another thread's change to the index reader makes it cheaper and was not measured with this one.
- When an enemy's AI starts still follows frame pacing: the spawn and the AI start are served once a frame (`enemy_gallery::service`), so a frame that runs two fixed ticks starts it a tick later. That is older than this change (it is what made the long frames delay it by 4 to 26 ticks) and is not changed here.
- Remaining frames of 25 to 43 ms in these runs are at the tour's screenshots or at no spawn; not looked into.

## Verdict

PASS: no frame over 22 ms at any enemy spawn in either run on a quiet PC, 46 ms at most with other builds running (before: 0.3 to 3.9 s); spawns and behaviour unchanged.

## Next

Trace the executable's area enemy loading to replace the [Host] note, run a door into an area whose enemies stand at once, and move the spawn and AI start onto the fixed tick so frame pacing cannot shift them.

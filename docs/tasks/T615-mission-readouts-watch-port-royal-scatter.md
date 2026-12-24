# T615 — Mission readouts in the HUD slot table (the timer and the stopwatch), and Port Royal's scattered medals

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12, briefed by the coordinator for burba's issue pass. Issue #53 (its mission-widget and
Port Royal medal items). Gate: HUD and missions in the test room; no final gate is inferred. Prerequisites: T428
(mission gauges), T553 / T554 (counts and the timer), T321 (Port Royal medals), T417 (the carried counters), T593 /
T594. Build identity: detached worktree from local `main` `430aa1ba`, package 0.1.2. Source: the selected Steam KH2FM
build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t615\`
(`t615-notes.md`; decompiles `out\d1`..`out\d11`, data `out\f1`..`out\f3`, references `out\r1`..`out\r6`, operand
searches `out\o1`, `out\o2`; `out\ard-missions.txt` and `out\missions-all.txt`, the census of every mission an area
names; dumped mission scripts and their listings in `msn\`). Plain Ghidra 12.1.4 headless on the read-only project
copy `ghidra-kh2-t593`, no MCP. Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t615\` (`l1`..`l3`, `m1`,
`s1`..`s4`, each with its `.jsonl`, `.out` and `.err`; `run.ps1`; `carried-ca.txt`, the Port Royal byte scan;
`clippy.txt`, `cargo-test.txt`). Configs added to `.local\test-room`: `t615-tt06-letter.json`,
`t615-ca09-medal.json`, `t615-ca01-sea.json`, `t615-tt36-kinoko.json`.

## What the executable does

- **The widget kinds.** FUN_1403a31a0 makes kind 4 the timer (mission +0x128), 5 the counts, 6 the gauges, 7 the
  combo counter, 8 YS::MISSION_SCORE (no installed mission has one) and 9 **YS::MISSION_WATCH** (mission +0x328,
  FUN_1403fc2b0; T428 called it "the 2D widget"). Every one goes through FUN_1403fc150 (slot 3 + its place in the
  list, side +0x12, layout +0x10).
- **The stopwatch.** Its +0x30 (FUN_1403fb190) keeps the record's first value as its time (+0x40). Its show
  (FUN_1403fb100) makes a dk::TIMER of its own (FUN_14017b660 -> FUN_14018d490) with +0x1ea0 = that time, where
  the mission timer's (FUN_14017b8a0 -> FUN_14018d1a0, the global one) has -1, the game clock. FUN_14018d830 shows
  +0x1ea0, or the clock when -1; the last seconds' numerals only come for -1. 4:39 (`trap_mission_set_watch`,
  FUN_140433650) sets the time when a record made the watch; 4:45 (`trap_mission_disable_watch`, FUN_140433660 ->
  FUN_1403fa070) takes it down.
- **Who has one.** The census over every mission an area names (`mission_census` now reads `ard_missions`' list,
  so the lettered and named missions count too) finds kind 9 in the Twilight Town jobs (TT06_LETTER_02,
  TT06_BAGGAGE_02, TT07_POSTER_02, TT07_WORM_02), the skateboard runs (CA02_SKATE_01), PO09_MS401_FREE and the five
  Mushroom XIII missions. Their trigger 3 reads a minigame record (14 for the letters): score type 4 (a best time)
  -> `set_watch(score, 0)`, else `disable_watch(0)`. So the watch is the RECORD row above the job's TIME.
- **The readouts stack.** FUN_14018d1b0 registers the frame group's height (its UiPadding, FUN_140192de0) in the
  HUD slot table at the record's slot and side (FUN_140182b10), and FUN_14018d830 first follows the stack of the
  lower slots (FUN_140182c60), then places the frame at that y. So a timer under a stopwatch, a gauge or a count
  sits below them, and a count under the timer (the Port Royal MEDAL missions, MU07_MS106) sits below it.
- **Port Royal's scattered medals.** Every class's spawn setup (FUN_1403b4bd0 / FUN_1403b3080) reads the spawn
  record's byte +0x31; in Port Royal a battle object (+0x6c8 bit 1, which only YS::BTLOBJ's constructor
  FUN_1403d2da0 sets) carries that many medals, and any other object scatters them at once (FUN_14040b6c0): per
  medal two draws of the shared stream (a distance up to 300, a direction: sin for x, cos for z), the point
  dropped to the floor (FUN_1403f3dd0 with 1000, 200, mask 4) and lifted 6.2, then the prize made (FUN_1403dc950,
  three more draws) with flag 4 (never runs out), its velocity zeroed and its update FUN_140413a80 with 1 (it
  sits; every 30 frames it probes the floor again).
- **Which object.** Objentry type 22 objects are made by FUN_1404129d0 by sub type; sub 6 is YS::PRIZE_CA
  (FUN_14040b540, a PRIZEOBJ, which also registers itself as the medal list DAT_142ae9e80). A scan of the
  installed Port Royal spawn records for byte +0x31 finds one such object: ca01's PRIZE_CA_SEA (0x898, type 22
  sub 6, 123 medals) in set b_61, which program 54 (CA01_MS204, the Grim Reaper at the harbor) places. The PLAYER
  and M_EX950 records with the byte are battle objects (already `Carried`).

## Changes

- `enemy::world::Watch` in `Teamwork`; `traps::mission`: 4:39 and 4:45.
- `test_room::boss`: kind-9 records (`Mission::watch`, `CountWidget::watch`); the watch is defined and shown with
  the mission.
- `test_room::mission_readout` (new): the timer's and the stopwatch's dk::TIMER readouts, registered in the HUD
  slot table before the gauges and counts are made and placed once all have registered (the record order's
  effect), each following its slot's stack; the stopwatch shows its time fixed as first drawn. `Hud::mission_timer`
  is now a `Readout`, `Hud::mission_watch` new; `mission_readout` events in the log. [tour aid]
  `KH2RW_TOUR_RECORD=<index>:<state>:<value>` sets a save minigame record as the mission loads.
- `visual::mission_timer`: `quads_at` (a y for the frame) and `height`; the `Side` comment corrected (+0x1ea0 is
  the stopwatch's time, not the side).
- `enemy::traps::medal`: `scatter_offsets`, `sitting_medal`, `SCATTER_RADIUS`, `SCATTER_LIFT`.
- `test_room::medal_scatter` (new): Port Royal's type-22 objects with the byte scatter their medals as the area's
  spawns are placed (hook in `area_enemies::tick`); `medal_scatter` event. `boss::medal_tick` logs `medals` (out,
  Sora's) every 100 ticks.
- `data/examples/mission_census.rs`: an optional third argument, `ard_missions`' output, to census every mission
  an area names.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS (see `cargo-test.txt`) |
| New unit tests: the watch natives; the readouts' stacking and release; the scatter's draws and reach | PASS |
| TT06_LETTER_02 (tt06 program 195) with no record (`l1`) | PASS: the watch is taken down by the script, the timer is alone at the top (`mission_readout` timer slot 4, y 0) |
| The same with record 14 = (4, 5025) (`l2`, `l3`) | PASS: RECORD 01'23"75 at the top left, TIME under it (`l3`: watch slot 3 y 0, timer slot 4 y 18 from its first frame) |
| CA09_MEDAL (ca09 program 22, `m1`) | PASS: the timer sits under the information window (y 45), the MEDALLIONS count under the timer |
| CA01_MS204 (ca01 program 54, `KH2RW_AREA_ENEMIES=1`, `s4`) | PASS: `medal_scatter` 123 medals around PRIZE_CA_SEA, all 6.2 above the floor; Sora picked up 51 by tick 100 and 75 by 200, 48 left out |
| The scattered medals in a capture | Only the centre one is in view in `s2` / `s4` (the start overlay's camera faces the ship); the rest are shown by the log only |
| By hand, or side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The scatter's centre is the spawn point (the object's +0x670 as set up); the sitting medal's 30-frame floor
  re-probe (FUN_140413590) is not modelled, so a medal over no floor never falls.
- [I] "Not a battle object" is applied as objentry type 22; only sub 6 (PRIZE_CA) was checked against the class
  tree, and it is the only Port Royal record with the byte.
- The stopwatch reads its time when the HUD first draws it, after the mission script's first step; the
  executable shows the widgets when FUN_1403a35c0's state 0 lets it, later. The readouts are taken down at once;
  the executable plays an exit (FUN_14018d140: groups 5 and 0xb) first.
- Gauges made in the same frame as a count of a lower slot still start above it and ease down (unchanged).
- In `s4` the CA01_MS204 SORA / BOSS counts stay 0 although Sora holds 75 medals: the mission script's count loop
  was not looked into.
- Item 4 of the issue (commands while hanging) was traced only in part (`t615-notes.md`): the command request
  (FUN_1403d6fc0) lets the other command kinds through while a command range is active and hands them to the
  class's vt+0xf8 / vt+0x138, which were not followed; nothing changed in the rewrite.

## Verdict

PASS for the stopwatch, the readouts' slots and Port Royal's scattered medals in the runs above; hand play and a
side-by-side comparison are NOT RUN.

## Next

#53: the class methods a command reaches while hanging and ACTION_HANG's flags; mode 6's anchor shape (kind 0x11)
and follow-object gate; a Scan run on a secondary HP pool; dynamic camera-collision objects.

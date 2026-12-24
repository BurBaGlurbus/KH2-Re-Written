# T1230: the gallery's spawn queue holds a whole area's placement, so the Ambush (MU01_MS102) clears; MU07_MS106 and CA09_MS104 only needed a full-length run

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1230 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213, T1217 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 946321e0 |

## Problem

T1211's sweep ran three missions only by forcing their end. A re-sweep with
T1217's defeat aid (private `msweep4*.txt`) still showed them open.

- MU01_MS102 (the Ambush, step 268): the mission script clears on signal 2.
  Gauge 0 is the morale bar, filled to 80 by 4:8; its trigger 6 lowers it
  by each hit's share of the struck object's HP (parts 1 and 15), and 0x88
  (gauge empty) fails it.
  - Signal 2 comes from the area's units (FUN_1403fed40): every placed
    ordinary enemy down. mu01's point 365 places five Shadows (M_EX020).
    Only two ever stood, so the units never all went down.
  - The gallery's request queue held 32 (`MAX_PENDING`). mu01 places 30
    props (F_MU080/090/100) before the Shadows, so the last three Shadows'
    summons were dropped ("queue is full", with no event).
- MU07_MS106 (the Summit, step 288) clears on its 60-second timer (0x4a),
  which is about 3600 ticks. The sweep's runs were 1500 frames long.
- CA09_MS104 (step 345) clears on its 60-second timer too.

## Change

- `enemy_gallery.rs`: `MAX_PENDING` is `2 * MAX_ACTORS`, so a whole
  area's placement (at most `MAX_ACTORS` summons) and the fights they
  start fit in the queue.

## Steps

1. Disassembled MU01_MS102, MU07_MS106 and CA09_MS104, and decoded their
   records.
2. Dumped mu01's sets with `ard_sets`. Followed the placement in the run
   log: 35 were placed and 32 summoned.
3. Ran the steps unattended (0-based):

       KH2RW_STORY_STEP=267 KH2RW_TOUR_DEFEAT=200:30 ... --frames 3000
       KH2RW_STORY_STEP=287 KH2RW_TOUR_DEFEAT=200:30 ... --frames 5000
       KH2RW_STORY_STEP=344 KH2RW_TOUR_DEFEAT=200:30 ... --frames 4500

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/p267*`,
`p287` and `q344`.

- p267 (before the change): the tour defeats serials 376 and 377 but not
  378, 379 or 633. Unit 365 never clears, and gauge 0 stays at 80.
- p267b:
  - All five Shadows and the four group-point enemies fall at tick 200.
  - Units 999, 978, 365 and 1007 clear, then signal 2.
  - MU01_MS102 ends with code 7, and story signal 7 (`104_END_L`) moves
    the story on.
- p287: count 0 reaches 561. TIMEOVER comes at tick 3713, MU07_MS106 ends
  with code 7, and story signal 7 (`113_END_L`) plays event 113.
- q344: CA09_MS104 ends with code 7 at tick 3710, and story signal 7
  (`ca09_ms104`) moves the story on.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed file | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` (clean worktree at 946321e0 with this change) | PASS |
| Story runs p267b, p287, q344 | PASS: each mission ends by its own signal |
| `cargo test` | NOT RUN (standing rule) |

## Uncertainty

- The engine's object list has no 32-request limit. The queue length is
  this rewrite's own; the new bound is the gallery's actor cap.
- The aid downs everything at once. The morale gauge's fall under real
  hits is not exercised: the defeat aid makes no damage record, and the
  Shadows' part is neither 1 nor 15.
- Comparing against the installed game is NOT RUN.

## Verdict

PASS for MU01_MS102, MU07_MS106 and CA09_MS104 in test runs. The P11 gate is
not advanced.

## Next

- DC02_MS100 / DC00_MS101: Minnie must reach zone tag 417 for her Finish
  (253, shape group 1).
- CA03_MS106: five barrels to Launch (273).
- Then Space Paranoids, Hollow Bastion, Agrabah, the 100 Acre Wood and
  Halloween Town.

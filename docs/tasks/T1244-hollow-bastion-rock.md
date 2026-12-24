# T1244: Hollow Bastion's rock (hb21, FM_MAP1_ROCK_OFF) breaks and sets its flag

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1244 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 7fa259d2 |

## Problem

Story step 495 (census row 495, step.sh 494) is hb21 with programs
[0, 1, 2]. It waits on signal 7. The evt program 2 entry sets flag 0x10a4
(FM_MAP1_ROCK_OFF) when that signal fires. T1213 found that nothing
raises 7. Breaking the rock in the field was NOT RUN.

The rock is F_HB070, object 2495, in spawn set `m_50` of map program 0.
It has two entries, both spawn type 1, so each stands only at its own
entrance: 2 (serial 13) or 3 (serial 194). A story hop arrives by entrance 0,
so the rock is not there. A player reaches hb21 by those doors
(`KH2RW_STORY_ENTRANCE=2` in a run).

F_HB070 raises no signal. When it breaks, its `dead` act calls 1:70 three
times and then sets 0x10a4 itself with 0:14 (word 2145). Flag 0x10a4's
00progress script sets hb21's map program to 1 (the set without the rock)
and its evt program to 0. So the game moves on by the flag, not by signal 7.

The rewrite passes a script's 0:14 requests to the area's progress only
while a mission's script runs (`boss::mission_tick`). hb21 has no mission,
so the rock's flag was dropped.

## Change

- `source/main/src/test_room/boss.rs` (`mission_tick`): with no mission,
  the field objects' progress requests still go to the area's progress
  (`Progress::set`, which runs the flag's script). The script world then
  gets the area's flag words, as it does in the mission case.

## Evidence

Run t494f: step 494, `KH2RW_AREA_ENEMIES=1 KH2RW_STORY_ENTRANCE=2
KH2RW_TOUR_DEFEAT=300 KH2RW_TOUR_DEFEAT_SPARE=F_HB070
KH2RW_TOUR_CHASE=F_HB070:120:30`, 4000 ticks. Sora strikes the rock down
from HP 200. Its `dead` act runs at tick 2115, and `script_progress_flag`
0x10a4 FM_MAP1_ROCK_OFF follows at tick 2116. Before the change (run
t494e), the same run broke the rock and set nothing. The runs and logs are
kept in private storage.

## Checks

- `cargo clippy -p main --all-targets --locked -- -D warnings` on
  7fa259d2 plus this change in a clean worktree: PASS.
- `rustfmt --check` on the changed file: PASS.
- `cargo test`: NOT RUN.
- Re-entering hb21 to see map program 1 without the rock: NOT RUN.
- Play by a person: NOT RUN.

## Uncertainty

- [U] What the three 1:70 calls before the flag do was not traced.
- [I] Any field object's 0:14 now sets its flag in rooms without a
  mission. Only F_HB070 was run.
- [U] What raises signal 7 for the evt entry, if anything, is still unknown.
  The flag makes that entry's write unneeded here.

## Verdict

PASS for the test run of step 494. P11 is not advanced.

## Next

The BB12 lamp-3 steps question.

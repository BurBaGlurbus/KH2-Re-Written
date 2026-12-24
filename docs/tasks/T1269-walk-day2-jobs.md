# T1269: Twilight Town's Day 2 job totals on the story walk; no flag guessed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1269 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1268 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 666e991c |

## Ask

Stage B of "all flags and story 1:1". Day 2's job flags
`206_END_work01`, `work02_01..03` and `work03` were off the walk. The
walk set `207_END_L` (0x0835) itself, its last guessed flag.

## Findings

The job missions (TT06_WORK_LETTER and the others on the board) have
an end routine; it was read from a linear disassembly of the mission
script, a private, temporary census trace. The routine:
1. Stops if 207_END_L is set.
2. Pays the job (trap 1:280, `trap_sheet_add_munny`).
3. Reads the save's munny (trap 1:261, `trap_sheet_munny`,
   FUN_1404311c0: save+0x2440). The rewrite's own trap table names both
   traps.
4. Sets one flag with trap 0:14:

| munny | flag |
| --- | --- |
| at least 2000 | 206_END_work03 (0x8df) |
| at least 1200 | work02_03 (0x8e2) |
| at least 800 | work02_02 (0x8e1) |
| at least 200 | work02_01 (0x8e0) |
| below 200 | work01 (0x8dd) |

These flags write tt08's evt programs 12–14 and tt07's arrival. Hayner's
talk then jumps to program 109, 110 or 111 (events 207a/b/c), and that
program's entry sets 207_END_L. Reaching 2000 also starts 207c at once
from tt07, through event 261b.

The job board's answers are signals 0x3c..0x41
(`visual::world_menu::TT_PT_A/B`).

## What changed

In `area::story_chain` (a development aid, not a game rule):
- `job_total_flags` reads a mission script's (threshold, flag) pairs
  from its trap 1:261 comparisons.
- `take_job_total` runs when the walk raises MISSION_COMPLETE for such a
  mission. Each job passes the next threshold. The goal (2000) comes
  with the board's last job, so all six jobs are done and all five flags
  set.
- `waiting_rank` ranks Twilight Town's job-board signals before every
  other entry that has no flag, so the walk takes the jobs before
  Hayner's talk.

## Evidence

Private, in kh2-story-flags-out:
- `census37.txt`, `census38.txt`, `census39.txt`;
- `flagtable17.tsv` (before the sixth-job change);
- `tt06_letter.txt` (the script listing).

| | T1268 | now |
| --- | --- | --- |
| flags the walk sets itself (guesses) | 1 (207_END_L) | 0 |
| story flags set at the walk's end | 1078 | 1083 of 1453 |
| story flags ever set on the walk | 1086 | 1090 in flagtable17; 1091 expected with the sixth job (not recounted) |

## Checks

| Check | Result |
| --- | --- |
| rustfmt on `story_chain.rs` | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| census walk | PASS: hops 30–44, six jobs, then 261b, 207c and 207_END_L |
| full test suite | NOT RUN (owner's rule) |

## Uncertainty

- The pay per job depends on how the player did it. The walk's "one
  threshold per job, the goal with the last" picks a run that sets every
  flag. A real player may skip work01 (a first job that pays 200 or
  more) or end Day 2 before the sixth job.
- The ranking of the job board before Hayner's talk is the walk's choice,
  not a rule of the game.

## Verdict

PASS for the Day 2 flags on the walk and for a walk with no guessed
flag. FAIL for "every flag 1:1": the Port Royal ship stages and the
one-off branches remain.

## Next

- Make the TT12_WORK_BOX run aid independent of exact ticks.
- The "go back" place after a load.

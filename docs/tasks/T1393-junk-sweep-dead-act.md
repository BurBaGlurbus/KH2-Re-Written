# T1393: Junk Sweep's junk runs its `dead` act, so the job counts down (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1393 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1278's second resume item) |
| **Owner** | Claude for burba (story thread, worktree story-189) |
| **Prerequisites** | T1278, T1391 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at ee43beb5 plus T1390 to T1392 and this change, worktree `story-189` |

## Problem

In Junk Sweep (story step 40, TT07_WORK_CLEAN) each hit counted (82), and all nine pieces of junk
"died". But count 1 (nine pieces) never dropped, so the job never ended. The mission counts it
down on 130 (CLEAR_GIMMICK), and nothing raised 130.

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, `RefsTo`, `DumpData`, read-only project copy):

- The junk's script (F_TT040), when a hit finishes it, calls `obj_dead` on itself. That trap calls
  the object's class routine at +0xb0 (FUN_1403d3f10, unless +0x26e bit 2 is set).
- For the battle classes, +0xb0 is FUN_140419d10 (ZAKO, through FUN_1403dbaf0 and FUN_1404117a0)
  or one of the thunks FUN_1404106c0, FUN_140411600 and others. All of them reach FUN_140410af0.
- FUN_140410af0 starts the act named `dead` (DAT_1405cf140) when the object's act table has one
  (FUN_1403ca880 / FUN_1403cae60), handles the drops when there is a sheet, then sets the dead
  mark (FUN_1403d2e80).
- The junk's `dead` act makes the junk jump off. When it lands, the act raises 130 (1:144). The
  mission counts 130 down and ends at COUNTMIN (14).
- The wage routine reads count 0 (hits): 10 or fewer pays 50, 15 or fewer pays 30 (routine 308),
  else 10 (routine 323).

## Change

- `enemy::traps::state` `obj_dead`: an object finishing itself that has a `dead` act and no dead
  mark runs `die` (the `dead` act and the dead mark), as the boss case already did. Before, it
  was finished and removed at once, so the act never ran.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`: `gh/rdead.txt`, `gh/ddead/`, `gh/dd2.txt`,
`runs/jk1.jsonl` (before), `runs/jk2.jsonl` (after).

Run jk2: `KH2RW_STORY_STEP=40`, `MODE=combat`, `KH2RW_AREA_ENEMIES=1`,
`KH2RW_TOUR_CHASE=F_TT040/F_TT120/F_TT130:60:10`, `KH2RW_TOUR_TAP_ATTACK=8`, 6000 frames.

- 130 is raised nine times (ticks 429 to 729), once for each piece. Count 1 goes 9 → 0, and
  COUNTMIN (14) comes at tick 730.
- `mission_end` code 7, rank 2; `script_munny` 0 → 30. The job took 15 hits, and the script pays
  30 for 15 or fewer.
- At tick 1730 `story_signal` 7 sets `tt07_work_clean_END` (2264), story event 254b.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings` | no findings in the changed code (3 old ones in main, not touched) |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| Nine pieces counted, job end, wage, END flag (scripted) | PASS |
| Covering unit test | NOT RUN: none of the kept tests covers `obj_dead`; none added (owner's small-suite rule) |
| Full test suite | NOT RUN (owner's rule) |
| A person sweeping | NOT RUN: the aid chased and struck the junk |

## Uncertainty

- Every non-boss object that calls `obj_dead` on itself and has a `dead` act now plays that act
  instead of vanishing at once. That is what FUN_140410af0 does. Other rooms' objects were not
  re-toured.
- +0x26e bit 2 (which skips +0xb0) is not modelled.
- The drops FUN_140410af0 hands out for an object with a sheet are left to the rewrite's existing
  death path.

## Verdict

PASS for Junk Sweep's start, end, wage (the 30 tier) and END flag in a scripted run.

## Next

T1394 (Poster Duty).

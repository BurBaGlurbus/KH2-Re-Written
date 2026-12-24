# T1465: Stage C run record: Hollow Bastion 2 to the ending (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1465 |
| **Gate** | P11 story progression (#189), Stage C (continuous story runs) |
| **Owner** | Claude for burba (story thread, worktree story-189f) |
| **Prerequisites** | T1452 (Stage C part 3, Disney Castle to Halloween Town, steps 351-545) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at b5269890 plus T1453, T1454, T1457-T1464 (test builds `binK` to `binS`), worktree `story-189f` |

## Question

Go on from T1452 in story order (Hollow Bastion 2, the second visits, Twilight Town, The World
That Never Was) in chained runs, and run one unbroken process from New Game with every fix in.
Where does it stop, why, and what was played versus stood in for?

## How it ran

As T1452 (`KH2RW_CHAIN=1`, `KH2RW_STORY_DRIVE=1`, `KH2RW_EVENT_SKIP_AT=30`,
`KH2RW_WM_AUTOPLAY_LAND=1`, a private `KH2RW_SAVE_DIR`, the executable copied under another
name). After each stop the chain was started again from the story-step aid at the step before
it. Logs, the run script and the stack sampler used for stop 31 are private, outside the
checkout. No Gummi route came up: the second visits are reached from the world map once their
routes are open.

## Steps: what did what

From the drive's log, steps 546-979 (the story walk's step 979 is the secret movie after the
staff roll; 980-1284 are the Final Mix after-game). Each step counted from the run that passed it.

| | Steps | By itself | Exit | Zone | Defeat | Raise | Warp | Object | Flag | Played or by itself |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Twilight Town, run-up to HB2 | 546-566 | 5 | 1 | 0 | 2 | 11 | 2 | 0 | 0 | 6 of 21 |
| Hollow Bastion 2, 100 Acre Wood, Space Paranoids 1 | 567-651 | 40 | 4 | 4 | 6 | 28 | 3 | 0 | 0 | 48 of 85 |
| Beast's Castle 2, HB, Light Cycle, 100 Acre Wood | 652-722 | 32 | 1 | 2 | 6 | 22 | 6 | 2 | 0 | 35 of 71 |
| Olympus Coliseum 2 | 723-742 | 9 | 0 | 0 | 4 | 4 | 3 | 0 | 0 | 9 of 20 |
| Land of Dragons 2 | 743-762 | 7 | 1 | 3 | 4 | 2 | 2 | 1 | 0 | 11 of 20 |
| Halloween Town (Christmas Town start) | 763-772 | 5 | 0 | 0 | 2 | 0 | 3 | 0 | 0 | 5 of 10 |
| Port Royal 2 | 773-800 | 11 | 2 | 0 | 6 | 4 | 2 | 1 | 2 | 13 of 28 |
| Agrabah 2 | 801-828 | 11 | 0 | 3 | 4 | 6 | 3 | 1 | 0 | 14 of 28 |
| Halloween Town 2 | 829-847 | 9 | 1 | 0 | 1 | 5 | 2 | 1 | 0 | 10 of 19 |
| Pride Lands 2 | 848-862 | 6 | 1 | 1 | 2 | 2 | 3 | 0 | 0 | 8 of 15 |
| Space Paranoids 2, HB | 863-902 | 25 | 0 | 0 | 2 | 11 | 2 | 0 | 0 | 25 of 40 |
| Twilight Town 3 | 903-926 | 11 | 1 | 0 | 4 | 4 | 4 | 0 | 0 | 12 of 24 |
| The World That Never Was | 927-973 | 23 | 3 | 2 | 8 | 7 | 4 | 0 | 0 | 28 of 47 |
| Ending (movie, staff roll, secret movie) | 974-979 | 6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 6 of 6 |
| **Total** | 546-979 | 200 | 15 | 15 | 51 | 106 | 39 | 6 | 2 | **230 of 434** |

Exit and zone are played (Sora walked there); defeat, raise, warp, object (a Final Mix mushroom
used) and flag (T1463) are stand-ins. The last fight (step 973) was a defeat stand-in. The five
Torn Page chests the walk opens (its steps 350, 502, 618, 743, 801) were opened by T1459's
stand-in; a run started part-way gives the pages before its start again, so those runs hold more
pages than a player would.

The chain stops on the screen after the staff roll (Save / End Game): nothing presses there in a
chain run, and the after-game starts from a clear save loaded at the title, which the chain does
not do yet.

## The unbroken run

- `ung4` (T1445-T1451): from New Game in one process to step 445, 100 Acre Wood: no Torn Page
  had been taken (stop 29b below).
- `ung5` was stopped by me at step 214: its build lacked the shadow fix and would have frozen in
  Olympus 2.
- `ung6` (every fix to T1461): from New Game in one process to step 468 (Hollow Bastion 2 with
  Port Royal), stopped by me there: without T1463 it would hold at Port Royal 2's medallion
  hunt.
- `ung7` (every fix here, build `binS`): started from New Game at 04:29 on 2026-12-20, still
  running when this record was written.

## Stops, causes, fixes

Numbered on from T1452.

| # | Where | Cause | Fix |
| --- | --- | --- | --- |
| 27 | hb10, step 568 | the drive walked Sora into the room's first event zone, which raised a later step's signal (event 203 before 202) | T1453 (aid) |
| 28 | Space Paranoids entry, steps 607-609 | TRON_IN clears TRON_OUT; the drive took the first unflagged step and went back to 607 for ever | T1454, T1460 (aid) |
| 29 | hb05 after event 117, step 614 | entrance 50 of [5, 0, 8] places no player; its arrival event 401 moves Sora on; the loader refused the room | T1457 |
| 29b | unbroken run, po00, step 445 | the walk opens the Torn Page chest; the drive never did, so the page chapter (0x2408) never opened | T1459 (aid) |
| 30 | hb01 event 417, step 649 | the event's own sound bank is past the 32 MiB read limit | T1458 |
| 31 | Olympus event 206, step 727 | the game froze at its frame 15: a shadow box with no finite bounds made the receiver grid walk 2^32 cells | T1461 |
| 32 | Port Royal ca05, after event 213 | a talk to the helmsman opened the sailing screen; nothing chose a row | T1462 (aid) |
| 33 | Port Royal ca13, step 792 | the medallion hunt ended in success after three of the walk's five rooms; ca13/ca14 run [0, 21, 0], so steps 792-793 can never fire | T1463 (aid) |
| 34 | Agrabah al14, step 810 | the carpet ride's programs place Sora as the carpet body, which the loader did not count as a player spawn | T1464 |
| 35 | after the staff roll | the ending screen waits for Save / End Game | none yet (see Next) |

Stop 31 was found by sampling the frozen process's stacks against its PDB (Windows dbghelp, a
private script): the main thread was in `actor_shadow::gather`; with `KH2RW_NO_SHADOWS` the event
played through, and with the fix it plays with shadows on.

## Fixes in this record

- **T1453** [test aid] The drive only walks into a zone that raises the step's own signal.
- **T1454** [test aid] The drive never goes back before a step it has passed.
- **T1457** A room with no player at its entrance opens when its programs start with an arrival
  event (signal 0) that jumps on. [U] Where the exe places Sora before that event is not traced.
- **T1458** An event reads its own sound banks to the 256 MiB stream-bank limit, as the area's
  ambient bed.
- **T1459** [test aid] Each walk step records the chest rows (Torn Pages, Atlantica's items) the
  walk opens there; the drive gives each once (item and opened bit), logged as a `chest` stand-in.
- **T1460** [test aid] A run started at `KH2RW_STORY_STEP=<n>` begins T1454's floor there.
- **T1461** The shadow receiver grid search is bounded: a box that is not finite finds nothing,
  one wider than the grid walks the grid's own cells.
- **T1462** [test aid] With the story drive on, a world screen nothing chose on gets Cancel.
- **T1463** [test aid] When a step's room runs other programs than the step's and the other
  stand-ins are spent, the step's flag is set as its entry would set it, logged as `flag`.
- **T1464** Agrabah's carpet body (P_EX100_AL_CARPET, objentry 0x4ff) counts as the player spawn,
  after the Light Cycle rider.

## Checks

| Check | Result |
| --- | --- |
| Hollow Bastion 2 through The World That Never Was and the ending reached in chained runs | PASS (scripted, stand-ins counted above) |
| Event 206 plays through with shadows on (standalone event run) | PASS |
| One unbroken process from New Game | NOT RUN to the end: `ung7` is still running; `ung6` reached step 468 |
| After-game (steps 980-1284) | NOT RUN: stop 35 |
| The fall retry (T1442) | NOT RUN: no fall happened |
| `cargo fmt` on the touched files | PASS |
| `cargo clippy` | not rerun for these edits; T1444's FAIL on lints already on main stands |
| Full test suite | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- Whether the medallion hunt really ends after three rooms in the exe, or the rewrite's mission
  ends early, is not checked; T1463 only lets the walk go on.
- T1457's and T1464's spawn choices follow the data, not a trace of the exe.
- The last fight and most mission ends were stood in for; whether the rewrite's fights can be won
  by play was not part of this run.

## Verdict

PASS for reaching the ending from Hollow Bastion 2 in chained runs with the stand-ins above.
FAIL for play without stand-ins (204 of 434 steps stood in for). NOT RUN for an unbroken run to
the end and for the after-game.

## Next

- `ung7` to its end, and its own count.
- The ending screen in a chain run (stop 35): save the clear and load it at the title, then the
  after-game steps 980-1284.
- Reduce stand-ins: talks, lock-ons and mission ends (most raised signals), fights the drive can
  finish by play.

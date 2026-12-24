# T1278: Twilight Town's Day 2–3 jobs run in the game (research record)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1278 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1258, T1269, T1271 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at 3f225c8f, plus a test-only change that was reverted before any commit |

## Question

Do the six jobs run in the field as a game? That is, does each job:
- start;
- place its pieces;
- run them on their scripts;
- end;
- set its munny and its END flag?

Until now they ended only on the census walk, or through
`KH2RW_STORY_STEP`'s forced signal.

## Steps

For each job, the room starts in tt05 and takes the job's walk step with
`KH2RW_STORY_STEP`:
- Mail 30, Cargo 32, Grandstander 34, Poster 36, Bee 38, Junk 40.

Two kinds of run:
- plain runs (`step.sh`, 2500 frames, no player stand-in);
- runs with the fight stand-in (`stepc.sh`, `--enemy-combat-tour`;
  Bee and Junk with `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=6000`, 6000
  frames).

Each job's mission script (`msn/us/TT0x_WORK_*.bar`, type 3) and its
objects' scripts were decoded with a private disassembler to find what
ends it.

## Evidence

Private, in kh2-story-flags-out:
- `runs/j30c`, `j32`–`j40`, `c34`, `c38`, `c40`, `e38`, `e40`;
- `raw/msn_us_TT0*_WORK_*.txt` and `raw/obj_F_TT0*.txt`;
- `gh/dc325.txt`, `gh/dcfa230`, `gh/dcfed40`.

What ends each job, from the decoded scripts:
- **Mail Delivery (TT06_WORK_LETTER):**
  - Signal 0x7b, which count 0's widget raises when it reaches its
    maximum (FUN_1403fa230). Each 82 adds one to the count.
  - The board (F_TT010) raises 82 in its trigger-11 case for command 450
    (0x1c2), not in Hop On (327). Which command 450 is and who offers it
    is not traced.
  - The mission hangs a callback on the board's command 327 through
    `trap_obj_reaction_callback` (1:325, FUN_14042c0d0 →
    FUN_1403b5fa0).
- **Cargo Climb (TT06_WORK_BAGGAGE):** signal 82, which the cart
  (F_TT030) raises once it is inside touch zone 118 and not in motion
  231.
- **Grandstander (TT06_WORK_PERFORM):** signal 0xe, a count falling to 0.
  The ball (F_TT020) raises 153 and 154 for the combo.
- **Poster Duty (TT07_WORK_POSTER):** each poster (F_TT060) raises 82;
  0x7b (the count full) ends it.
- **Bumble-Buster (TT07_WORK_WORM):** signal 2, every counted enemy
  down (FUN_1403fed40).
- **Junk Sweep (TT07_WORK_CLEAN):** count 1 falls to 0 (0xe, argument
  1). The junk (F_TT040/120/130) raises 82 and 130.

Results:

| Job | Starts, pieces placed and on their scripts | Ends in the field | Munny/flag |
| --- | --- | --- | --- |
| Mail Delivery | yes: TT06_WORK_LETTER, timer shown, the board F_TT010 placed (`skateboards` [1451]); the skaters are field townspeople | no | not set |
| Cargo Climb | yes: the cart F_TT030 | no | not set |
| Grandstander | yes: ball F_TT020 and ten audience; the stand-in hit the ball: six 153s, combo 6 | no (0xe not raised) | not set |
| Poster Duty | yes: 45 F_TT060 posters, F_TT000 | no | not set |
| Bumble-Buster | yes: F_PO090_TT bees | **yes**: tick 2023, DEAD_GROUP (3, point 243), DEAD_ALL (2), MISSION_COMPLETE with rank 2 | **tt07_work_worm_END set**, jump to tt07 entrance 52 |
| Junk Sweep | yes: F_TT040/120/130 ×3 each; counts [19, 9] | no: count 1 stays 9 | not set |

What is missing, job by job:
- **Mail Delivery:**
  - The room's board runs its trigger-11 cases natively
    (`skateboard_room`), not on its script. It has no case for command
    450, so its 82 is never raised.
  - `trap_obj_reaction_callback` (1:325) is not ported.
  - No stand-in rides the board.
- **Cargo Climb:** no stand-in pushes the cart up to zone 118.
- **Grandstander:** the stand-in only strikes when the ball is close.
  Which count falls to 0 (and why) is not traced.
- **Poster Duty:** no stand-in goes to the posters.
- **Junk Sweep:**
  - The fight stand-in goes for fighting enemies only, and the junk is a
    type-13 gimmick.
  - What raises 130 and lowers count 1 is not traced.

The FREE replays of these jobs (steps 96–106, 173–183) use the same
missions, so they share these results.

## Checks

| Check | Result |
| --- | --- |
| Six jobs start in the field | PASS |
| Bumble-Buster ends and sets its flag in the game | PASS |
| Mail, Cargo, Grandstander, Poster, Junk end in the game | FAIL |
| Replays run | NOT RUN (same missions) |
| Munny paid at a job's end | NOT RUN: no munny readout in the log |

## Uncertainty

- The stand-ins are not a player. A job that does not end may still end
  for a real player when only the aid is missing; Grandstander's and
  Junk Sweep's counts are not explained.
- I briefly let type-9 objects (Struggle audiences) into the battle host
  to test Mail Delivery. That was a misread of which objects the job
  uses, and the change was reverted, not committed.

## Verdict

PASS for one job of six (Bumble-Buster). FAIL for the other five, each
with what is missing listed above.

## Next

1. Mail Delivery: trace command 450 and the board's case for it, port
   1:325, and add a board-riding stand-in.
2. Then Poster Duty, Cargo Climb and Junk Sweep: a stand-in that goes to
   a model's pieces in turn.
3. Grandstander's count.

## Stopped here (owner's order, 2026-12-11 20:40Z)

The story-flags work (#189, T1263–T1278) stops here. Everything is
committed and nothing of it is left uncommitted. Resume at:
1. **Mail Delivery:** trace command 450 (0x1c2):
   - what offers it while Sora rides;
   - F_TT010's trigger-11 case at 1942, which raises 82;
   - `trap_obj_reaction_callback` (1:325, FUN_14042c0d0 →
     FUN_1403b5fa0).
   Then a stand-in that rides the board.
2. **The other four jobs:**
   - Cargo Climb: push the cart to zone 118;
   - Poster Duty: go to the posters;
   - Junk Sweep: what raises 130 and lowers count 1;
   - Grandstander: which count falls to 0.
   Then the replays.
3. **The 10 story flags off the walk (T1277):**
   - START2A and 201202_END;
   - the two jump-only programs (hb01 92, mu01 14);
   - FREE_OFF and 109_END_B;
   - FM_NAZO_ON and 0x080f/0x1057, whose setters are not found.
4. **Stage C:** not started. It is one unbroken run per world, the whole
   story with a save and load, the list of forced ends, and a real-save
   comparison.

BB12 lamp 3 stays BLOCKED until the owner watches the real game.
Private research stays in kh2-story-flags-out. Run aids:
- step.sh, stepc.sh;
- runs/bin/KH2RW77.exe, built from 3f225c8f plus the reverted test
  change.

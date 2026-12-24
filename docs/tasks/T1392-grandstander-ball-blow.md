# T1392: Grandstander's ball flies and lands, so the count runs out (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1392 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1278's second resume item) |
| **Owner** | Claude for burba (story thread, worktree story-189) |
| **Prerequisites** | T1278, T1391 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at ee43beb5 plus T1390, T1391 and this change, worktree `story-189` |

## Problem

In Grandstander (story step 34, TT06_WORK_PERFORM) the count never ran out. The ball (F_TT020)
died at HP 0 (fixed by T1391: it binds no sheet). After that it never left the ground. With the
take-off fixed, it rose about 4766 units and fell out of the room.

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, read-only project copy):

- Trap 6:25 (FUN_14053e0d0) cleans the direction of NaNs, zeroes its y, normalises it and scales
  it by the speed; the vertical part is the `up` argument (Y-down in the exe). It then calls
  FUN_1403b4da0(obj, 0x24): action `Ts::ACTION_TT_BALL_BLOW` starts at once. There is no wait for
  a take-off frame event.
- That action's frame (FUN_14053adf0) is a blow step:
  - the horizontal speed times the factor at SSTM +0x18 (BlowBrakeXZ), with a floor of 1.0
    (DAT_140623a80);
  - a rising vertical speed times SSTM +0x20 (BlowBrakeUp);
  - plus gravity (`_DAT_142b59350`, set at run time), capped by +0x138;
  - then a wall bounce (0.8, at most 5° a frame).
- The ball's script raises 153 on each hit and 154 on each LAND (trigger 14). The mission counts
  154 down from 5 and ends at COUNTMIN (14). The wage routine reads the best combo: at least 20
  pays 50, at least 5 pays 30, else 10.

## Change

- `enemy::sysobj`: new reaction `BallBlow`. `ball_blow_now` starts the blow at once with the
  horizontal floor 1.
- `enemy::sysobj::air`: `BallBlow` steps like a blow. On landing it touches down as a jump does
  (LAND fires), with no blow-landing motion.
- `enemy::traps::object` `tt_ball_blow`: the velocity is built as FUN_14053e0d0 builds it, and the
  ball enters the blow at once. Before, it armed a jump with an apex of `up² / 2G`.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`: `gh/ball/` (FUN_14053e0d0, FUN_14053adc0,
FUN_14053adf0, FUN_14053b4d0), `gh/dd.txt`, `runs/gs4.jsonl`.

Run gs4: `KH2RW_STORY_STEP=34`, `MODE=combat`, `KH2RW_AREA_ENEMIES=1`,
`KH2RW_TOUR_CHASE=F_TT020:60:10`, `KH2RW_TOUR_TAP_ATTACK=8`, 6000 frames.

- 153 on each hit and 154 on each of five landings. The count goes 5 → 0, and COUNTMIN (14) comes
  at tick 1517.
- `mission_end` code 7, rank 3; `script_munny` 0 → 10. The best combo was 4, and the script pays
  10 below 5.
- At tick 2517 `story_signal` 7 sets `tt06_work_perform_END` (2266), story event 253c. The ball
  is not killed.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings` | no findings in the changed code (3 old ones in main, not touched) |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| Ball flies and lands, count runs out, job end, wage, END flag (scripted) | PASS |
| Covering unit test | NOT RUN: none of the kept tests covers the blow; none added (owner's small-suite rule) |
| Full test suite | NOT RUN (owner's rule) |
| A person juggling the ball | NOT RUN: the aid chased and struck the ball |

## Uncertainty

- The gravity global is set at run time. [I] The rewrite's blow gravity stands for it.
- The wall bounce is not built: a ball struck into a wall stops there instead of bouncing back.
- A combo of 5 or more (the 30 and 50 wages) was not reached by the aid.

## Verdict

PASS for Grandstander's start, end, wage (the 10 tier) and END flag in a scripted run.

## Next

T1393 (Junk Sweep).

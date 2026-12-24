# T1390: Mail Delivery takes one letter per press and ends in the field (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1390 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1278's first resume item, T1361's FAIL) |
| **Owner** | Claude for burba (story thread, worktree story-189) |
| **Prerequisites** | T1278, T1359, T1361 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at ee43beb5 plus this change, worktree `story-189` |

## Problem

T1361 left Mail Delivery with one FAIL: one press could deliver more than once. After Deliver
(450), the rider played motion 264 for one tick, and the next tick the riding routine put 252 or
254 back over it. Deliver was then offered again at once, so a press held for a few ticks counted
the same skater several times, and five deliveries could all go to one skater.

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, read-only project copy):

- FUN_14040d810 turns a motion's range triggers into the object's +0x18c word. Ranges 0, 1 and 2
  set bits 2, 3 and 4 (the motion-change window, `& 0x1c`). Bits 1 and 14 do not come from a
  range.
- The skateboard ride routine FUN_14053c4e0 (and FUN_14053bf30 / FUN_14053c040) changes the
  rider's motion only while `+0x18c & 0x1c` is set.
- The board's motion set (F_TT010.mset, read with the `motion_triggers` example):
  - 252, 253 and 254 (riding) carry range 0 over the whole motion, and range 26 with 327.
  - 264 (Deliver) carries no range 0..2. Its range 26 (state 327) starts at frame 35, and range 16
    at frame 42.
- So 264 plays out and the queued 252 follows it. Deliver's record needs state 327 (flag 0x40,
  chain 327). Until frame 35 the skaters' shapes are not offered, and the taken command stays held
  in mode 8, which a press does not take. One press delivers one letter.
- The skater's trigger-11 case for 450 (n_ex690_skate_r) switches no reaction group off. Nothing
  in the scripts stops a second letter to the same skater from a new press after frame 35 of 264.
  That is the executable's rule, and the rewrite keeps it.

## Change

`skateboard_room`:
- `window_bits`: the riding frame's window bits come from the ranges 0..2 of the capture Sora plays
  at its current frame. Before, they were always on.
- [I] While the captures still load, and the shown motion is not the board's, the window is still
  taken as open.
- Bits 1 and 14 stay stand-ins. The module notes say so.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`:
- `gh/d810/` (FUN_14040d810, FUN_14053c4e0, FUN_14053b920, FUN_1403b6a10);
- `runs/ml1`, `ml2`, `ml3` (.jsonl, .out).

Runs: `KH2RW_STORY_STEP=30` on `story-tt05-img.json`, `--autoplay`, with `KH2RW_BOARD_DELIVER=1200`
(Triangle held for 10 ticks at each of five skaters, 100 ticks apart):

| | T1361 (ml7/ml8) | now (ml1-ml3) |
| --- | --- | --- |
| Deliveries per 10-tick press | up to 5 | 1 |
| Skaters reached | 1 | 5, one letter each |
| Presses during 264 | taken | `reaction_ignored` (hold, mode 8) |
| Count 0 full (0x7b) | tick 1210 | tick 1602 |

After the fifth letter (ml3):
- `mission_end` code 7, rank 2. The job took 26 s, inside the script's 60 s for rank 2.
- `script_munny` 0 → 30. The script's rank-2 wage is 30 (TT06_WORK_LETTER's routine 312).
- `206_END_work01` (0x8dd) is set, because the munny total is under 200.
- At tick 3448 `story_signal` 7 sets `tt06_work_letter_END` (2258). Story event 252b jumps to tt06
  entrance 52.
- The autoplay's own camp menu was open from 2600 to 3446, and the story signal waited for it.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --check` on the changed file | PASS |
| `cargo clippy -p main --lib --no-deps --locked -- -D warnings` | no findings in the changed code; 3 findings elsewhere on main (boss.rs:59, reaction_command.rs:566, world_map/made.rs:222), not touched |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| One delivery per press, five skaters, job end, wage, END flag (scripted) | PASS |
| Full test suite | NOT RUN (owner's rule) |
| A person riding and pressing | NOT RUN: the deliveries were scripted (the aid stands the rider at each skater) |

## Uncertainty

- The riding frame's bits 1 and 14 are still stand-ins.
- The aid places the rider. It does not steer the board to the skaters.
- Whether the real game lets a second press after frame 35 of 264 give the same skater a second
  letter was not watched. The scripts and the exe's search allow it.

## Verdict

PASS for one letter per press and for Mail Delivery's start, end, wage and END flag in scripted
runs. T1361's FAIL is closed.

## Next

Poster Duty, Cargo Climb, Junk Sweep and Grandstander (T1278's second item).

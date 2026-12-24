# T1425: Cargo Climb pays once: a motion change drops what was queued (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1425 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1391's open item) |
| **Owner** | Claude for burba (story thread, worktree story-189b) |
| **Prerequisites** | T1391 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at 17462a8b plus this change, worktree `story-189b` |

## Problem

T1391's run cg5 paid Cargo Climb twice: +10 at the end (tick 4405), then +10 again at tick 4472.
I took the second payout for the test aid hitting the cart after the end. It was not. Sora's
commands were already locked by then (no hit came after tick 4400). The cart started its `finish`
act a second time by itself.

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, read-only project copy) and from the decoded
scripts:

- The job's script (TT06_WORK_BAGGAGE), on 82, pays the wage (1:280) first and only then checks the
  lock (4:55) before ending. A second 82 would pay again.
- Signals reach the mission through FUN_1403aabe0 → FUN_1403f4980, which posts trigger 10 to the
  scripts in DAT_142ae5d88 with no check of the mission's state.
- The mission end (4:3 FUN_1404334c0 → FUN_1403a41e0) sets DAT_142a11400 bit 1, which locks the
  commands. Sora cannot hit the cart after the end.
- The cart (F_TT030): its trigger-1 loop starts the act `finish` while it is in zone 118 and its
  motion (1:15) is not 231. `finish` changes the motion to 231 with 1:12, raises 82, waits for 231
  to end and halts.
- 1:12 is FUN_14042b3b0 → FUN_1403c6dc0. FUN_1403c6dc0 zeroes the motion queue's indices
  (`param_1[10]`, +0x50) first, whether or not the motion changes.
- In cg5 the last hit (tick 4400) started the flinch motion 47, which queued idle behind it. The
  rewrite's 1:12 kept that queue, so idle followed 231 at tick 4471. The loop then saw a motion
  other than 231 and ran `finish` again, which raised 82 and paid again. In the exe the queue is
  gone and 231 stays.

## Change

- `enemy::traps::object` `motion_change` (1:12): clears the motion queue before the change, as
  FUN_1403c6dc0 does.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`: `gh/sig/` (FUN_1403aabe0, FUN_140433560,
FUN_140433570), `gh/sig2/` (FUN_1403b4270, FUN_1403f4980), `gh/clr/`, `gh/clr2/` (FUN_1404334c0,
FUN_1403a41e0), `gh/mc/` (FUN_1403c6dc0, FUN_1403c86a0, FUN_14042b3b0), `runs/cg5.jsonl` (before),
`runs/cg6.jsonl` (after).

Run cg6: `KH2RW_STORY_STEP=32`, `MODE=combat`, `KH2RW_AREA_ENEMIES=1`, `KH2RW_TOUR_END=6500`,
`KH2RW_TOUR_CHASE=F_TT030:90:10::-58,-4064`, `KH2RW_TOUR_TAP_ATTACK=6`, 6500 frames.

- 82 at tick 4400 only. `mission_end` code 7, rank 3; `script_munny` 0 → 10, once.
- `story_signal` 7 sets `tt06_work_baggage_END` (2259), as in T1391.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings` | no findings in the changed code; 3 old ones in main (boss.rs:59, reaction_command.rs:566, world_map/made.rs:222), not touched |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| One payout, job end, END flag (scripted) | PASS |
| Covering unit test | NOT RUN: none of the kept tests covers 1:12; none added (owner's small-suite rule) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Every script's 1:12 now drops what was queued, as in the exe. Scripts that queue a motion (1:13)
  and then call 1:12 lose the queued one. That is the exe's behaviour, but other rooms were not
  re-toured for it beyond T1427's two.
- The rewrite's own callers of `Sysobj::motion_change` (landing, Magnet, the friends) are
  unchanged. Whether each of them is FUN_1403c6dc0 in the exe was not checked.

## Verdict

PASS: Cargo Climb pays once in a scripted run. T1391's open item is closed.

## Next

T1426 (Poster Duty's end).

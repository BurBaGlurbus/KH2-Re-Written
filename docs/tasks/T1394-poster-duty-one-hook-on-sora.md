# T1394: Poster Duty counts one poster per leap (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1394 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1278's second resume item) |
| **Owner** | Claude for burba (story thread, worktree story-189) |
| **Prerequisites** | T1278, T1390 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at ee43beb5 plus T1390 to T1393 and this change, worktree `story-189` |

## Problem

In Poster Duty (story step 36, TT07_WORK_POSTER) nothing went to the posters at first. With the
test aid pressing Post (448 and 449) at each poster, Sora leapt and posted, but one leap could
count twice: the poster he had left kept reading his frame marks and raised its 82 again.

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, `RefsTo`, read-only project copy) and from the
decoded scripts:

- The poster's script (F_TT060), on trigger 11 for Post, runs its leap through `obj_hook` (1:112)
  as a thread hooked on Sora. Sora holds one hook (+0xd48). FUN_14042ca20 stops the thread he held
  before when another object hooks him.
- The leap thread lerps Sora to the poster and waits for Sora's motion trigger pulse 1 (frame
  event kind 9: frame 27 of capture 252, frame 42 of 253). Then it raises 82 and plays the effects.
- 448 resets the shared chain count (static 33,8) and adds one, and 449 adds one. At 3 or more
  the leap uses capture 253, else 252.
- The mission adds one to count 0 on each 82. When count 0 reaches its maximum it raises 0x7b,
  and the wage routine pays 100 within 90 s, 50 within 120 s, else 30.
- The mission record's count 0 (sub-record kind 5, read with the `mission_census` example):
  first 0, maximum 20.

## Change

- `test_room::enemy_battle` `drop_older_player_hooks`: each script here keeps its own stand-in of
  Sora. Before the actors run, a hook on Sora that a script started since the last look stops the
  hooks other scripts still hold, as FUN_14042ca20 does.
- `test_room::enemy_script`: `player_hook` and `drop_player_hook` for that.
- Tour aids (reaction_command): `KH2RW_TOUR_RC_SHAPE` looks for a floor around a shape that has
  none under it; `KH2RW_TOUR_RC_ROTATE` stands Sora 120 from the next poster on a side with a
  floor. Test aids only.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`: `runs/po4.jsonl` (before), `runs/po5.jsonl` and
`runs/po6.jsonl` (after), `msnlist.txt`.

Runs: `KH2RW_STORY_STEP=36`, `KH2RW_TOUR_RC_SHAPE=448,449`, `KH2RW_TOUR_RC_ROTATE=40`,
`KH2RW_RC_PRESS='*'`, 6000 frames.

| | po4 (before) | po5 (after) |
| --- | --- | --- |
| Posters posted by tick 600 | 4 | 4 |
| Count 0 at tick 600 | 6 | 4 |

- In po5 each of posters 4 to 7 raised one 82 (ticks 332, 372, 427, 548).
- Posters 8, 9 and 10: the aid stands Sora where the room has no floor near the poster. The leap
  starts from the air, Sora's capture is cut by Fall after two ticks and no 82 comes. In po6 the
  aid reached poster 10 first and Sora was left in action Scripted(7) for the rest of the run.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings` | no findings in the changed code (3 old ones in main, not touched) |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| One count per leap (scripted) | PASS |
| Job end (20 posts), wage, END flag | NOT RUN: the aid reached 4 of the 20 |
| Covering unit test | NOT RUN: none of the kept tests covers hooks; none added (owner's small-suite rule) |
| Full test suite | NOT RUN (owner's rule) |
| A person posting | NOT RUN |

## Uncertainty

- The room has seven poster objects (4 to 10) and the job needs 20 posts. Whether a poster takes
  more than one post, or new posters come out, was not traced.
- The order in which the rewrite steps scripts stands for the exe's hook order within a frame.

## Verdict

PASS for one count per leap. Poster Duty's end, wage and END flag: NOT RUN.

## Next

- Poster Duty: why Sora is placed in the air at posters 8 to 10 (or bring him there another way),
  how 20 posts are reached, and then the end, wage and END flag.
- Cargo Climb's second payout (T1391) and Grandstander's wall bounce (T1392).
- T1277's ten flags still off the story walk.

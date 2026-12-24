# T1426: Poster Duty ends: 20 posts, pays and sets its END flag (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1426 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1394's open item) |
| **Owner** | Claude for burba (story thread, worktree story-189b) |
| **Prerequisites** | T1394 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at 17462a8b plus T1425 and this change, worktree `story-189b` |

## Problem

T1394 left Poster Duty's end unchecked. The job needs 20 posts, and the scripted runs reached 4 to
6, because the test aid left Sora in mid-air, on the ground below a platform, or hanging from a
ledge for the rest of the run.

## Where the 20 posts come from

- tt07's spawn set m_53 (read with the `ard_sets` example) holds 41 poster objects (F_TT060,
  serials 77 to 117) around the area, not seven. The earlier runs only reached the first ten.
- Each poster takes one post: after Post (448 or 449) its trigger-11 handler calls 1:54 on its
  own collision group 1, so its Post shape goes off.
- The mission (TT07_WORK_POSTER) adds one to count 0 on each 82 (4:6). Its record (kind 5) sets
  count 0's maximum to 20. Reaching the maximum raises 0x7b (COUNTMAX), whose handler pays:
  within 90 s 100, within 120 s 50, else 30.

## What the leap does

The poster's leap thread (F_TT060, functions 425 and 943/1060, hooked on Sora with 1:112):
- captures Sora's motion 252, or 253 for a third post in a row (1:29);
- lerps him over 20 ticks (sine ease) to 100 before the poster's face (helper 197, 0:35 by 100
  along its facing) and 120 up;
- queues FALL (1:13, motion 4) behind the capture.

If the lerp carries Sora over a ledge, the rewrite's walk-off check cuts the capture into Fall
(T1394's "posters 8 to 10"). In the exe a captured Sora's ground check was not traced.

## Change (test aids only; no game rule changed)

`test_room::reaction_command`:
- `KH2RW_TOUR_RC_ROTATE` stands Sora on the floor 100 to 200 before the next poster's face, where
  the leap takes him. With no floor there within 250 below it, it uses `stand_by_floor`:
  - rings 120 to 600 out, sixteen ways each;
  - a floor within 250 below first, then 500, then 800;
  - a poster with none is skipped.
- He is dropped there from rest (`tour_drop`), facing the poster. A ledge he caught is let go of,
  so a hang no longer stops the tour. The spot becomes the aid's home.
- `KH2RW_TOUR_RC_SHAPE` uses `stand_by_floor` when its own spots have no floor. It never stands
  Sora in mid-air any more.
- An event `tour_rc_rotate` logs each actor, its yaw and the spot.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`:
- `tt07_ard.txt`, `msnlist.txt` and the `mission_census` output;
- the decoded F_TT060 script in `kh2-story-flags-out\raw`;
- `runs/po7`, `po8`, `po9`, `po10` (.jsonl).

Run po10: `KH2RW_STORY_STEP=36`, `KH2RW_TOUR_RC_SHAPE=448,449`, `KH2RW_TOUR_RC_ROTATE=40`,
`KH2RW_RC_PRESS='*'`, 7000 frames.

- 20 posts (82) counted. COUNTMAX (0x7b) comes at tick 3076.
- `mission_end` code 7, rank 1; `script_munny` 0 → 100. The job took about 46 s (the room was up
  at tick 282), and the script pays 100 within 90 s.
- `story_signal` 7 sets `tt07_work_poster_END` (2261).

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings` | no findings in the changed code (3 old ones in main, not touched) |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| 20 posts, job end, wage, END flag (scripted) | PASS |
| Full test suite | NOT RUN (owner's rule) |
| A person posting | NOT RUN: the aid stood Sora at each poster and pressed for him |

## Uncertainty

- A leap that crosses a ledge is still cut into Fall in the rewrite. A player standing anywhere
  else in a poster's shape could still hit it. Whether the exe keeps a captured Sora off the walk-off
  check was not traced.
- The 50 and 30 wage tiers were not reached.
- Some posters' actor positions read y 0 in the aid's log (posters 9, 10, 11, 18). Their spawn
  heights are 250 and more. Their posts still counted.

## Verdict

PASS for Poster Duty's start, end, wage (the 100 tier) and END flag in a scripted run. All five
Day 2 jobs now end in scripted runs.

## Next

- A captured Sora and the walk-off check (the exe's capture action).
- T1277's ten flags still off the story walk.

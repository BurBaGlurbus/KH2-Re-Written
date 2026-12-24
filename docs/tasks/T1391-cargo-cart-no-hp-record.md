# T1391: Cargo Climb's cart has no HP record, so hits push it to the top (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1391 |
| **Gate** | P11 story progression (#189), Day 2 jobs (T1278's second resume item) |
| **Owner** | Claude for burba (story thread, worktree story-189) |
| **Prerequisites** | T1278, T1390 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW built from local main at ee43beb5 plus T1390 and this change, worktree `story-189` |

## Problem

In Cargo Climb (story step 32, TT06_WORK_BAGGAGE) the cart (F_TT030) died after a few hits: the
rewrite gave every object the default HP and took it away. Nothing pushed the cart up the hill,
so the job never ended.

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, `FindDisp`, `RefsTo`, read-only project copy):

- An object's HP/status record (+0x5c0) is written only by FUN_140411350 (trap 2:9,
  `btlobj_set_sheet`, through FUN_140431a70) and FUN_1404112b0 (trap 2:95, through FUN_140431aa0).
- FUN_1403d3ba0, the damage step, applies no damage when +0x5c0 is 0. The hit's reaction (knock,
  blow) still runs.
- The cart's script (F_TT030) and the Grandstander ball's (F_TT020) never call 2:9 or 2:95. The
  junk (F_TT040) calls 2:9.
- The cart's trigger-1 loop: in zone 119 it slides back (1:111). In zone 118, with its motion not
  231, it starts its act `finish`, which plays 231, raises 82 and then halts. The mission's 82
  handler ends the job; its wage routine pays 50 within 30 s, 30 within 60 s, else 10.

## Change

- `enemy::damage`: `apply_damage` returns 0 when the object has no sheet (`sys.sheet == 0`).
- Tour aid `KH2RW_TOUR_CHASE` (area_enemies): several models split by `/`, the nearest live
  actor, and an optional fifth field: `<x>,<z>` puts Sora on the far side of the target from that
  point (so his hits push it toward it), or `downhill`. Test aid only.

## Evidence

Private, in `%USERPROFILE%\kh2-story-189-out`: `gh/disp5c0.txt`, `gh/s112`, `gh/r112.txt`,
`tt06_ard.txt` (zone 118 activator), `runs/cg5.jsonl`.

Run cg5: `KH2RW_STORY_STEP=32`, `MODE=combat`, `KH2RW_AREA_ENEMIES=1`,
`KH2RW_TOUR_CHASE=F_TT030:90:10::-58,-4064`, `KH2RW_TOUR_TAP_ATTACK=6`, 8000 frames.

- The cart takes 0 damage and climbs. It enters zone 118 at tick 4404, plays 231 and raises 82.
- `mission_end` code 7, rank 3; `script_munny` +10. The job took over 60 s, and the script's
  wage for that is 10.
- At tick 5405 `story_signal` 7 sets `tt06_work_baggage_END` (2259), story event 251c.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings` | no findings in the changed code; 3 old findings in main (boss.rs:59, reaction_command.rs:566, world_map/made.rs:222), not touched |
| `cargo build --release -p main --bin KH2RW --locked` | PASS |
| Cart pushed to the top, job end, wage, END flag (scripted) | PASS |
| Covering unit test | NOT RUN: none of the kept tests covers damage; none added (owner's small-suite rule) |
| Full test suite | NOT RUN (owner's rule) |
| A person pushing the cart | NOT RUN: Sora was placed behind the cart by the aid |

## Uncertainty

- In cg5 a second 82 came at tick 4472 and paid another 10. The aid kept hitting the cart after
  the end; its motion left 231 and it ran `finish` again. The rewrite still hands signals to a
  mission that ended. Whether the executable would pay twice was not traced.
- Every object without a sheet now takes no damage. Objects that relied on the old default HP to
  die (if any) were not surveyed.

## Verdict

PASS for Cargo Climb's start, end, wage and END flag in a scripted run.

## Next

T1392 (Grandstander's ball).

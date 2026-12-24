# T1060 — A grabbed script object plays the grab, not its own clip (Riku's Reflect)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba ("all enemy reaction commands"). Gate: combat (P19
work); no gameplay gate moves. Prerequisites: T436–T448 (enemy and boss reaction commands), T444
(final Xemnas's crowd of lasers). Build: local `main` at `5a0a5b3d` plus this change, built in the
worktree `../KH2FinalRewrite-rc` (branch `wt/enemy-rc`) with its own target directory; release
for the runs. Source: the selected Steam KH2FM build 15194255, validated at each run; the install
was only read. Plain decompiles already in private research (FUN_1403c6cc0 under
`research/command-deck-20261020/capture/`); no Ghidra MCP.

## Finding

In the final Xemnas's crowd of lasers (eh20 btl74), Reflect 651 was taken but Riku turned no beam
back. A debug run showed Riku's stand-in captured into 255 with 77 of 78 ticks left, yet its
motion word had the end bit set. The stand-in is a world object, so `begin_tick` went on stepping
its own clip (slot 0 of the room's set) and marked that clip's end. The laser contact test
(FUN_140538920) refuses a reflect pose that has played out, so every beam struck him.

FUN_1403c6cc0 plays the captured slot in the victim's own motion state (`+0x158`, with the
captor's set at `+0x2b8` and the slot at `+0x180`), so the victim's own clip does not run while
the capture does, and `+0x180` reads the captured slot.

## Changes

| Change | Where |
|---|---|
| `begin_tick` does not step an object's own clip while a capture plays; the end bit comes from the capture (`World::tick_captures`) | `game/enemy/src/sysobj/frame.rs` |
| `sysobj_motion_id` (1:15) answers the captured slot while a capture plays | `game/enemy/src/traps/object.rs` |

## Runs

Private run folder `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\` (`bossrun.sh`, `runs/`).
`KH2RW_TOUR_ACT_ACTOR=1 KH2RW_TOUR_ACT_SWEEP=100000 KH2RW_TOUR_ACTS=atk_crowd_laser
KH2RW_TOUR_TAP_ATTACK=6 bash bossrun.sh eh 20 74 0 <name> 3000`.

| Run | Build | Riku | Sora | 651 taken |
|---|---|---|---|---|
| `eh20R` | main `5a0a5b3d` | 3,061 struck, 0 reflected | 3,255 reflected, 7 struck | 1,800 (every tick: the offer never went away) |
| `eh20F` | this change | 4,266 reflected, 2 struck | 2,457 reflected, 4 struck | 22 |

No script fault in either run.

## Checks

- `cargo fmt --all --check`: PASS.
- `cargo clippy -p enemy --all-targets --locked -- -D warnings`: PASS.
- Tests: NOT RUN (the project keeps two tests; neither covers this). The run above is the check.

## Uncertainty

- Nothing was compared with the installed game running.
- The captured clip's own frame events and ranges are not dispatched on a script object [U]; only
  its length and end are kept.
- Riku is still a stand-in: the pose the script captures him into is not played on the drawn
  member [U] (T444).

## Verdict

PASS for the slice: Riku's Reflect turns the beams back in the room.

Next: B_EX400's Merge (682), never offered although he is blown.

# T1119 — Enemies' texture animation follows their motions (#163)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy presentation in the test room only; no gate moves. Prerequisites: `face_animation`
(texture animation on the room's models, with the asks of Sora, the party and the townspeople). Build identity: local
`main` at `83bcc308` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder
outside the checkout (another thread's uncommitted edits were in the working tree; this change touches none of their
files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the roster runs `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\face1`,
`face_B_HE100` and `face_B_AL020` with `KH2RW_FACE_LOG=1`. No new Ghidra pass: the rule is the one
`face_animation` already follows (FUN_14040d810 case 0x17 -> FUN_1403cd890 -> FUN_1401a8a20).

## What was left

#163, engine pieces: "Range 0x17 (`FUN_1403cd890`), a model's texture animation, used by many bosses." Enemy
models already played their idle texture animation (blinks), but nothing handed them what their motion asked for.

## What the game does

A motion's range trigger 0x17 asks, while the motion's frame is in the range, for texture animation number
`parameter 0` on every texture node whose id map holds it. The node plays that animation from its top and goes back
to its idle one when nothing asks.

## Changes

- `face_animation::motion_asks`: the numbers a motion's 0x17 ranges ask for at an event frame.
- `enemy_gallery::present`: each frame, an enemy in battle hands its root the numbers its playing motion asks for at
  its event frame (`BattleActor::motion`, `BattleActor::frame`). The texture animation system already reads them
  from the root of the model's parts.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster B_HE100, B_EX140, B_AL020, B_CA000 (`face1`) | PASS. Besides Sora's model, two enemy models show pages played on request (`asked: true`) |
| Roster B_AL020 alone (`face_B_AL020`) | PASS. The enemy's page (environment 2) is asked 23 times and idles otherwise |
| Roster B_HE100 alone (`face_B_HE100`) | Its pages only idle: none of its motions in the run asked |
| A capture of an asked face | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- A range's last frame is taken as included, as for the party and the townspeople.
- While a motion blends in, the asks are the new motion's at its frame.
- Enemies outside battle (inspection actors with no brain) ask for nothing.

## Verdict

PASS for the change: an enemy's texture animation plays what its motion asks for.

## Next task

#163: range 0x33 is settled (T852: no reader); `obj_set_stealth`'s draw (T1110) and frame event 31 remain.

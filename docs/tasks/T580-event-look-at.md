# T580 — Event look-at (opcode 0x36): the head turns in cutscenes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread ("work through more issues on the github"),
briefed by the coordinator. Issue #177. Gate: development of the event player; no final gate is inferred.
Prerequisites: T500 (event opcodes decoded). Build identity: local `main` after `39294601`, package 0.1.2; checked in
a clean worktree at that commit with only this change on top, because the shared folder held other threads'
unfinished edits. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run; the install was
only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111\lookat-spec.md`
and `lookat\out` (plain Ghidra 12.1.4 headless, read-only project copy b6, no MCP). Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111\look1`, `look-tt-1-101`, `look-tt-2-204`, `look-tt-2-102`.

## What the executable does

- 0x36 (FUN_1402d0fd0): a start builds the direction `(-cos a · sin b, cos a · cos b, sin a)` from the record's two
  angles (a = +8, b = +c, radians wrapped) and starts the actor's look controller in mode 3 (FUN_1403e56f0); a release
  (FUN_1403e4f70) ramps the weight from where it is to 0 and keeps the direction. Ticks = frames × 2; a ramp of two
  ticks or fewer takes one (FUN_1403b7810). A new start restarts the weight at 0. The weight steps linearly each
  object tick (FUN_1403e4d80 -> FUN_1403b77c0) and reaches the pose eased, `(1 - cos(π t)) / 2`.
- The bone is the first default-on kind-12 entry of the model's object collision (FUN_1403e4f90), not the kind-20
  one (that is the field's object look). Models without one ignore 0x36.
- The applier is a branch of the anb evaluator's per-bone loop (FUN_1401d3b80 / FUN_1401d60f0): after the bone's
  motion and constraints, its local Y lerps toward the aim and the basis is rebuilt with three cross products keeping
  its X; the subtree follows. In mode 3 the aim is `dir · fix(parent) · inverse(parent)` (FUN_1401d26a0 levels the
  parent frame when its X is within ~49° of vertical), not normalised. MotionRAW ignores it.

## Changes

- `data::object_collision`: `LOOK` (12) and `look_bone` (the default group mask test).
- `data::model_pose`: `fix_frame`, `apply_look_direction`; the existing point look shares the new `turn_bone` tail;
  `Skinning::sample_evaluated_with` lets a caller edit the evaluated matrices before skinning (not for MotionRAW).
- `event::look_at`: the 0x36 replay (`look`) giving each actor's direction and eased weight at a frame.
- `main::cutscene`: actors carry their look bone (read from the mdlx's BAR type 23); `present` applies the look
  before skinning, so head attachments follow; the event log starts with a `look_at_setup` line (records, bones).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (clean worktree) | PASS |
| `cargo test --locked --no-fail-fast` (clean worktree) | PASS apart from the known `frame_limit` wall-clock flake under load, which passes alone |
| New unit tests: look bone by kind 12 and group mask; event aim in the levelled neck frame (yaw/pitch 0, pitch -60°); `fix_frame`; the ramp, ease, release, one-tick ramps and restart | PASS |
| tt02 event 102 (`look-tt-2-102`) | PASS for the wiring: 9 look records; look bones Roxas 0x6e and others read; the scene plays to its end |
| The turned heads seen on screen; side by side with the game | NOT RUN (the captured frames show no faces) |

## Uncertainty

- Whether the event player or the actor's tick runs first in an update (first frame weight 0 or 1/ticks) [U].
- Collision groups switched off for event actors at build [U]; the default mask is used.
- The field NPC talk look (mode 1 after the talk turn, gated by +0xbf8) is not ported; its writer is [U].

## Verdict

PASS for the change: the look-at path is translated from the exe and runs in an event; the visual result is not
confirmed.

## Next

A capture at a look record's frame with a face in shot; the NPC talk look.

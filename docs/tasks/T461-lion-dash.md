# T461 — Pride Lands: lion Sora's dash and dash jump

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project thread (GitHub issue #167). Gate: lion movement; no final gate is inferred.
Prerequisites: T460 (player classes), T330/T332 (world bodies). Build identity: local `main` at `6d3175e` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\world-players-20261107\lion\lion-spec.md` with its decompiles (`vt\`, `d1..d3\`), call-site and offset scans; SSTM floats read from a private 03system dump; run output under `%USERPROFILE%\kh2-wp-out\`.

## What the executable does

- Lion Sora (object 650, P_LK100) is a `YS::SORA` of kind 7: objentry +0x57 reaches obj+0xde0 through FUN_1403df930 → FUN_1403a7cb0 → FUN_140405030. His movement block is PRTY record 7 (walk 2, run 18, jump 185, turn π/24).
- The Square handler FUN_1403a81f0 tries the dash first: kind 7, on the ground in the ground-move action, a command window open, the stick pushed and ability bit 166 (item 0x20e) → action 0x16 `ACTION_LKDASH`.
- `ACTION_LKDASH` (enter FUN_140424240, move FUN_140423d20, motion select FUN_140423ef0): a burst of PRTY +0x24 (32) along the request, motion 202 then 201. While Square is held the run is forced at 32 with inertia PRTY +0x28 (0.94), stick or not. A turn of 35° or more (SSTM +0xbc = cos 35°) skids (203 / 204 by the cross product's sign, blend 12), otherwise the loop (201, blend 8). Letting go plays 202 then the skid, and trots at SSTM +0xcc (12) with SSTM +0xc4 (0.95) for SSTM +0xc0 (60) ticks; then 202, the land motion 5 and the idle, decaying by SSTM +0xc8 (0.9).
- Jump while held (FUN_1404241b0): the jump height with forward speed 32, `ACTION_LKDASH_JUMP` (0x1a) at the take-off (obj+0x648 = 5). In the air the request is 32 along the stick or the facing (FUN_140424330), 0 after a spell (bit 18). Landing (FUN_1403cb2a0 with 0x16) dashes again; walking off a ledge in the dash enters 0x1a too (FUN_1404240e0).
- Other lion rules found by the scan of obj+0xde0: no magic finisher (already ported), the Drive rows greyed (FUN_140401d60, T460), limits with Donald or Goofy unavailable (FUN_1403e7800), no Guard (PTYA set 7 has no record 0x0b), the skid dust effect 0x2711 in 203/204 (FUN_1403a92c0).

## Changes

- `player::lion`: the tuning (PRTY words 9/10 and SSTM +0xbc..+0xcc), the dash's phases, the skid choice, the release, the dash jump's take-off and air speed, with tests.
- `player::Player`: `lion_tuning` (set while the body is kind 7) and `lion`; the Square branch, the ground dash tick, its own two-frame move step, the dash jump's air request, the landing back into the dash, the ledge, the spell's cut; the dash motions share ids with Sora's growth motions, so `in_air` treats them as ground while the dash runs.
- `drive_room`: the lion's tuning from his PRTY record and SSTM; while his body is on screen the dash is on and his abilities come from his own form record (the save's seventh, as the Abilities page's Lion row), or plrp's new-game record for kind 7 when the save has none.
- `world_player_tour` [Test]: `KH2RW_WORLD_PLAYER_TOUR=10,<area>` with `--autoplay` warps to the Pride Lands and presses a dash, a sharp turn, the release and a dash jump, logging `world_player` events.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` on the changed files; `cargo clippy -p main -p player --all-targets --locked -- -D warnings` in a private copy of `main` with only this work | PASS |
| `cargo test -p player --locked --lib` (dash, release and stop, dash jump and landing, tuning read) | PASS |
| Unattended Pride Lands run (lk05, `kh2-wp-out\lion4`) | PASS: kind 7 with ability bit 166; Square while moving bursts at 32 (202 → 201), a right turn of more than 35° skids (204), the release trots and runs down its 60 ticks, then 202, the land motion and idle; a second dash jumps forward at 32 into the dash jump. The Drive row is greyed. The run ended before that jump landed (the landing back into the dash is covered by the unit test) |
| Against the installed game | NOT RUN |

## Uncertainty

- "Square still held" is the controller's +0xc bit 2 [I]; the room uses the Square-held bit.
- The dash jump's air inertia (FUN_1404242f0's arguments) is not traced; the shared jump's is used.
- Attacking from the dash goes through the shared command code [I]; the trace found no kind test there.
- The skid dust effect, the Donald/Goofy limit rule and PTYA id 41's selector are not built.
- Ability bit 166 must be in the lion's record. plrp's kind-7 record of key 0 gives 0x208..0x20b; the dash's 0x20e is in its key-1 record, which no traced code applies. With no save the room takes both [I]; what grants 0x20e in a real game is not traced.

## Verdict

PARTIAL: the dash and dash jump follow the executable's routines; the dust, the limit rule and a check against the installed game are open.

## Next

The skid dust (effect 0x2711 from P_LK100's effect list) and FUN_1403e7800's limit rule.

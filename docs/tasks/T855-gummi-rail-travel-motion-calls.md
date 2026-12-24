# T855 — Gummi flight: enemies on the rail's frame travel with it; calls 3:126–132, 3:172; objects 847, 848, 1425, 522, 1397 run (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T855 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 26) |
| **Prerequisites** | T851 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125v` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r26c` (the wrappers and FUN_140206ba0, FUN_140216810 / 870 / a20 / b30);
- `r26d` (FUN_1401e6ab0, FUN_1401de150, FUN_140216890);
- `r26e.txt`, `r26f.txt`, `r26g` (obj+0x18's writer FUN_1401e7880; FUN_1401e7250 / FUN_1401e7580, on and off the rail).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g30.*`, `g31-r1l2`, `g31-r1l3`, `g31-r2l1`, `g31-r3l1`, and `g32.*` (route 2-1 with 3:128).

FUN_140227740 (3:128) is in `r26h`.

## What the original does

- **On the rail.**
  - FUN_1401e7580 (3:45) sets obj+0x1f8 bit 1 and turns the object's place, its obj+0x18, its facings and its obj+0x48 into the rail's frame (FUN_1401e8300). FUN_1401e7250 turns them back.
  - From then on the object's place is a place in the rail's frame, and its readers turn it into the stage's (FUN_1401e6ba0 → FUN_1401e8140). As the rail moves on, the object goes with it.
- **The object update** FUN_1401e7880: the script (vt+8 / +0x10), the motion player, then obj+0x18 = obj+8, then the velocity.

The calls (on the work area's object; the motion player is obj+0xb8):

| Call | Function | What |
| --- | --- | --- |
| 3:126 | FUN_140227650 → FUN_140206ba0 | a gb::CAPTURE_BONE record (object, bone, offset) on the list DAT_140af3080 |
| 3:128 | FUN_140227740 → FUN_140216dc0 | the motion player's queue is emptied (+0x38 and its linked entries) and motion `id` starts (+0x18), with two blend arguments |
| 3:127 | FUN_1402276a0 | \|obj+8 − obj+0x18\| (FUN_1401e6ba0, FUN_1401e6ab0, FUN_140140f50): how far the object is from its place at the start of the last update |
| 3:130 | FUN_1402277f0 → FUN_140216a20 | 1 when the motion has reached its end: its time (vt+0x30) at or past +0x28, with +0x20 bit 7 clear and +0x2c ≤ 0 |
| 3:131 | FUN_140227830 → FUN_140216810 | starts motion `id` unless it is negative or already playing |
| 3:132 | FUN_140227880 → FUN_140216870 | the playing motion's time |
| 3:172 | FUN_140227c00 → FUN_140216b30 → FUN_1401de150 | a sound `bank × 1000 + id` at the object's place; its handle goes to the motion player's +0x34 |

## Changes

- `gummi_flight`:
  - an object on the rail's frame is carried each tick from the frame before's rail matrix to this tick's, so it travels with the rail;
  - while one is on the rail, a `gummi_on_rail` record logs its rail-frame place every 120 ticks;
  - the script is given the motion's time (ticks since it began, as drawn) and its length (from the loaded model's motion);
  - 3:172's sounds are logged (`gummi_enemy_sound`).
- `gummi::script`:
  - the six calls;
  - `Scripted::on_rail`;
  - `State::last_place` (obj+0x18, taken after each script turn) and `capture_bones`;
  - `Event::Sound`;
  - `Frame::motion_frame` / `motion_length`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g30`) | PASS: objects 847, 848 and 1425 now run as well (11 types; only 524 is still short, of nine calls). Starts 546 → 613 (847: 64, 848: 2, 1425: 1). Leaves 330 → 392. No fault at start or while running. Two 3:172 sounds (848). Hits 129 and ship hits 6, as before. |
| Routes 1-2, 1-3, 2-1, 3-1 (`g31-*`) | PASS: 166 / 819 / 112 / 214 script starts, no fault; 3:172 sounds logged |
| Route 2-1 with 3:128 (`g32`) | PASS: 522 (43 starts) and 1397 run as well, no fault |
| An enemy on the rail's frame travelling with it | NOT RUN: in five stages no running script reached 3:45 (no `gummi_on_rail` record) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] Motion time counts one frame a tick, as the flight draws them; the game's motion player may advance at its own rate.
- [U] 3:130 with no model loaded answers 0, since the length is not known.
- [U] 3:128's two blend arguments are not used: the flight draws no blends.
- [U] 3:131's answer is whatever the routine leaves in its return register: 0 here.
- [U] 3:126's capture-bone list: its reader is not traced.
- [I] obj+0x18 is taken after the script's turn. The flight does not apply obj+0x48 velocity, so 3:127 measures what moved the object between turns.
- 3:172's sounds are logged, not played.

## Verdict

PASS for the slice: five more types run. Rail travel is built but not yet seen in a run.

## Next

#142:
- 524's nine calls (1401 and 1402 need the same nine): 3:93–95, 3:98, 3:106, 3:114, 3:135, 3:166, 3:167;
- play 3:172's sounds;
- a stage whose enemies go on the rail.

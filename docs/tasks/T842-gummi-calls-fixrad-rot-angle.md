# T842 — Gummi flight: calls 0:43, 0:83, 3:2, 3:29, 3:34 (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T842 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 19) |
| **Prerequisites** | T839 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125n` |

Private evidence (outside the checkout):
- in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`: `r19i` (FUN_1402128d0, FUN_140228010 → FUN_140213810, FUN_140226ab0 → FUN_1401e55f0), `r19j` (FUN_1401e53b0, FUN_1401e6790), `r19k.txt` (DAT_1405b4a18 = 57.295776), `r17g.txt` (gb::ENEMY's table);
- `research\enemy-ai-20261016\out\traps-all\traps\t0_043_14041e5e0.c`.

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g21.out` / `g21.err`.

## What the original does

- **0:43** `trap_fixrad` (FUN_14041e5e0) wraps an angle (FUN_1403b6f20), or answers 0 when it is not finite.
- **0:83** `trap_vector_rot` turns a vector about an axis, as the field's.
- **3:2** calls the object's table at +0x28. For gb::ENEMY that is FUN_1402128d0 → FUN_1401e53b0, which sets obj+0x1fc bit 0: the object goes at once. 3:17's bit 1 fades it first.
- **3:29** (FUN_140213810) answers the angle in degrees between the facing (obj+0x28) and the way to the ship (FUN_1403b7510 × 57.295776).
- **3:34** (FUN_1401e55f0) sets obj+0x1f8 bit 2, and bit 4 unless the model is G_EB100 / G_EB110.

## Changes

- `gummi::script`: the five calls, and a fourth static cell (0:83's).
- `enemy::traps::homing::rotate`: 0:83's turn, shared with the gummi scripts.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g21`) | PASS, no fault: the same 144 enemies ran as in T839, with the same results. No third type became runnable; the others still need 0:78, 0:84, 3:1, 3:27, 3:30, 3:38 … (`g21.err`). |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] 3:2's bit 5 branch (FUN_1401e5a10), 3:29's joint facing (obj+0x1fc bit 5), and what obj+0x1f8 bits 2 and 4 change are not traced.
- The weapon-on-joint placement (3:6) is still not built.

## Verdict

PASS for the calls; no third enemy type yet.

## Next

#142: the next calls (0:78, 0:84, 3:1, 3:27, 3:30, 3:38 …) and the joint placement.

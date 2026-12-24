# T844 — Gummi flight: calls 0:78, 0:84, 3:1, 3:27, 3:30, 3:38; the weapon joint is blocked (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T844 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 20) |
| **Prerequisites** | T842 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125o` |

Private evidence (outside the checkout):
- in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`: `r20g` (FUN_140226860 → FUN_1401e71b0, FUN_140226ba0), `r20h` (FUN_140228e30 → FUN_1401f0c40, FUN_140228050 → FUN_140215810); `r18a` (FUN_140215580: the joint at weapon +0x40 / +0x44);
- `research\enemy-ai-20261016\out\traps-all\traps\t0_078_14041d490.c`.

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g22.out` / `g22.err`.

## What the original does

- **0:78** `trap_vector_inter`: the second vector × (1 − t) plus the first × t (FUN_140140230), into its static cell. **0:84** `trap_vector_angle`: the angle between two unit vectors. Both are as the field's.
- **3:1** (FUN_1401e71b0): obj+0x48 = the way from the object to a given place, normalised; +0x54 = the given value, which it answers.
- **3:27** (FUN_1401f0c40): the weapon's flag 0x40.
- **3:30** (FUN_140215810): obj+0x470 bit 3.
- **3:38** (FUN_140226ba0): answers the motion player's +0x20 bit 1 (obj+0xd8).
- **The weapon on a joint** (3:6, FUN_1401f22d0 / FUN_1401f1b20 → FUN_1401e64e0): the muzzle is the joint's matrix in the object's model. The flight loads no enemy models or skeletons, so it is not built.

## Changes

- `gummi::script`: the six calls, a fifth static cell (0:78's), `State::flags_470`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g22`) | PASS, no fault, the same results as T839. No third type became runnable; the others still need 3:43, 3:44, 3:45, 3:53, 3:60, 3:61, 3:87, 3:113 … (`g22.err`). |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] 3:38 answers 0: who sets the motion player's +0x20 bit 1 is not traced, and motions are not played.
- [U] What obj+0x48 (3:1, 3:18) does in the object's update, what weapon flag 0x40 and obj+0x470 bit 3 change: not traced.

## Verdict

PASS for the calls; the weapon joint is blocked on enemy models.

## Next

#142:
- the enemies' models and skeletons (drawing them, and the joints);
- the next calls by use (3:113, 3:87 …).

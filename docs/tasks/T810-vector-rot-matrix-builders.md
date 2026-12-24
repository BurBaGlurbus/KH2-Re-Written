# T810 — `vector_rot` and `vector_rotx` checked against their matrix builders (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T810 |
| **Gate** | G-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 2) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\rot`, `rot2`, `rot3` (FUN_1403b75f0, FUN_1403b7560, FUN_1401aac80, FUN_1403b6fb0, FUN_1401411b0, FUN_1401a90c0, FUN_140142080, FUN_14013f900, FUN_1401a94c0).

#61 listed "`vector_rotx` and `vector_rot` assume the usual rotation matrix; the matrix builder was not read".

## Found

- `vector_rot` (0:83 -> FUN_1403b7560): FUN_1403b6fb0 builds the axis-angle matrix from the axis normalised on its xyz lanes (FUN_140142080, a zero axis left as it is) and the angle wrapped by FUN_1403b6f20. Its nine terms are the ones `enemy::traps::homing::axis_angle` already had, element for element; FUN_14013f900 applies it as `apply` does.
- `vector_rotx` (0:68 -> FUN_1403b75f0): FUN_1401aac80 wraps the angle again into (-pi, pi] by steps of 2 pi (FUN_1401a90c0, which leaves FUN_1403b6f20's result where it is), skips angle 0, and multiplies the identity by FUN_1401411b0's rotation about X (c, s in the second row, -s, c in the third): `axis_angle` about (1, 0, 0) gives the same matrix.

## Changes

- The doc comment on `vector_rotx` now states this; no behaviour change.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p enemy --locked` | PASS |

## Verdict

PASS: both match the executable's builders.

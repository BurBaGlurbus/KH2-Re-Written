# T839 — Gummi flight: table-0 vector calls and 3:6 / 3:11 / 3:25; G_EX300 runs (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T839 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 18) |
| **Prerequisites** | T837 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125m` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r18a` (FUN_140227d60 → FUN_140215580, FUN_140227c90 → FUN_140215d20, FUN_140228df0 → FUN_1401f2610). The table-0 calls follow the field's (`enemy::traps::math`, from their own traces).

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g20.out` / `g20.err`.

## What the original does

- **Table-0 calls:**
  - 0:4 / 0:5: the lane-wise sum and difference of two vectors (NaN lanes zeroed), each into its own static cell;
  - 0:7: normalises a vector in place, puts the length in w and answers it;
  - 0:23: the absolute value.
- **3:6** (FUN_140215580). Like 3:7, it makes a weapon on the object's list, here on a joint (+0x40 / +0x44 via FUN_1401f22d0), with the kind and speed as its sixth and seventh arguments.
- **3:11** (FUN_140215d20) turns the facing toward the ship by a share (0..1) of the way, renormalised.
- **3:25** (FUN_1401f2610) sets the weapon's flag 0x10 and its +0x97 (0..255).

## Changes

- `gummi::script`: the seven calls; three static cells (the place calls', 0:4's, 0:5's); weapons keep their joint and 3:25's option.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g20`) | PASS. Scripts now run for objects 512, 784, 785, 842 (G_EX300) and 1415 (G_EX300_R): 144 started (seven G_EX300s and two G_EX300_Rs among them) with no fault. Their guns made 171 weapons and fired 244 shots; 4 struck the ship (HP 177 → 127). The ship's shots struck 122 times, and 121 enemies left at their paths' ends. The flight reached the goal. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] A 3:6 weapon's joint place is not read; it sits at its offset from the object.
- [U] What 3:25's option (+0x97, flag 0x10) changes in the gun is not traced.

## Verdict

PASS: a second enemy type (G_EX300 and its variant) runs its own script.

## Next

#142: the next calls (3:2, 3:29, 3:34, 0:43, 0:83 …, by use), the enemies' own movement (obj+0x48), the saved ship's blueprint, and drawing the enemies.

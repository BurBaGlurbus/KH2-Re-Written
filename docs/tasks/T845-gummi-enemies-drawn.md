# T845 — Gummi flight: the scripted enemies drawn with their models (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T845 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 21) |
| **Prerequisites** | T832..T844 (the scripts, paths, facing) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125p` |

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g23\` (captures `gummi-00..05.png`; private), `g23.out` / `g23.err`.

## What the original does

- Each gummi object's `50gumientry.bin` row names its model (`obj/<model>.mdlx`) and motion set (`obj/<set>.mset`), as field objects do. The flight draws each object at its place, turned by its facing (obj+0x28, +0x38) and scaled by its enemyparam scale (FUN_140212f80).

## Changes

- `gummi_flight`:
  - loads the model of every object whose script runs, posed in its set's first motion slot that has one (`skateboard_room::posed_model`, as the carpet and boards are);
  - a new system `draw_enemies` makes an enemy's model when it appears, moves and turns it to its place and facing each frame, scales it by its enemyparam scale, and removes it once the enemy is destroyed or gone.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g23`, captures at 140, 200, 300, 450, 700, 1,000) | PASS. Models loaded for objects 512, 784, 785, 842 and 1415. The captures show them drawn in flight: a wave of G_EX200s in a column past the asteroid (`gummi-01`), two G_EX300s side by side (`gummi-03`). No script fault; the flight reached the goal. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The model's front is taken as its +Z in the scene (the exe's -Z, where G_EX200's guns point), with +Y up.
- The models hold their first motion's first frame; motions do not play (3:35 / 3:37 / 3:129 are kept, not played).
- The enemies whose scripts do not run yet stand undrawn, as before.
- The weapons on joints still need the joints' matrices (the posed model gives the parts' places, not the joints').

## Verdict

PASS for the slice: the scripted enemies are drawn in flight.

## Next

#142:
- the joints' matrices, for the weapons on joints;
- playing the enemies' motions;
- drawing the standing enemies;
- the next calls (3:43, 3:44, 3:45, 3:53 …).

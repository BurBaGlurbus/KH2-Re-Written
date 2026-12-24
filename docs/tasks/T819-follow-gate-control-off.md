# T819 — Mode 6's follow gate shuts while Sora's control is off (#53)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T819 |
| **Gate** | G-CAMERA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 7) |
| **Prerequisites** | T670, T809 (the follow gate's other terms) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125b` |

Private evidence (outside the checkout): FUN_1403bfa40 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\g53\`; FUN_1403b5dc0 in `r7h\`; the references to DAT_142a171e8 in `r7i.txt`; FUN_1403bf2c0, FUN_1403bf2e0 and their callers in `r7j.txt` and `r7k\`.

## What the original does

- FUN_1403bfa40, one term of Sora's follow gate FUN_1403a8e90, tests bit `type` of the control-off array DAT_142a171e8 (8 words). FUN_1403b5dc0 gives the type: 0 for the player class (+0x6c8 bit 7), so for Sora it is bit 0.
- FUN_1403bf2c0 sets a bit and FUN_1403bf2e0 clears one. The callers:
  - the scripts' `func_obj_control_off` / `_on` (1:42 and 1:43);
  - the event start and end (FUN_1403ad2d0 and FUN_1403acde0, bits 0 and 1);
  - two routines of the Drive family (FUN_140401410 and FUN_140400da0, bit 0);
  - two wrappers (FUN_140395650 / 660).
- The area start (FUN_14039ca10 -> FUN_1403bf810) clears the whole array.

## Changes

- `enemy::world`: one control-off store for the whole game (`CONTROL_OFF`, `control_off_test`, `clear_control_off`). `World::set_control_bit` writes it as well as the world's own copy.
- The room clears the store at an area change (`room_area.rs`).
- The follow gate shuts while bit 0 is set (`room_simulate.rs`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| A room where a script sets bit 0 | NOT RUN (none was looked for) |

## Uncertainty

- [U] The engine's own setters of bit 0 (event start, the two Drive routines) are not modelled. The room's events have cameras of their own.
- [U] FUN_1403bfa40's +0x124 bit 21 has no room state.

## Verdict

PASS at build level.

## Next

#53: the engine's setters of the bit and +0x124 bit 21, a run in a room whose script turns Sora's control off.

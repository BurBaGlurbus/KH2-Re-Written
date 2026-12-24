# T1137 — Item shop: the field Moogle shop draws its own model, the Moogle under its balloon (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the item shop's field presentation in the test room only; no gate moves. Prerequisites: T360 (the item shop
and its field points). Build identity: local `main` at `2cc8cae1` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): the extracted `00objentry.bin` (`research\issues-pass-20261111b\t591\data\`);
`bar_list` on `obj/SHOP_POINT.mdlx` and `obj/SHOP_POINT_SUB.mdlx` (model, texture and collision entries only); a
plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\sp1\`, `sp2.txt`:
FUN_14041a490 and its class table); the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\shop487`, `shop4a1`,
`sp-area-mu00-s`, `sp-area-tt06-s`, `sp-area-bb01-s`.

## What was left

#164's item shop list: "the SHOP_POINT's own Moogle model with its balloon (drew largely black, so the 0x487
sub-object stands in)". T360 drew SHOP_POINT_SUB (0x487, a standing Moogle) at every placement.

## What the data says

- The field placements of type 0x14 are SHOP_POINT (0x4a1, model `SHOP_POINT`) or SHOP_POINT_LOW (0x882), both on the
  N_EX960 motion set. The class constructor (FUN_14041a490) sets a flag for 0x4a1 only; the rest of the class isn't
  traced.
- `SHOP_POINT.mdlx` holds the Moogle hanging from a red balloon. With the room's current model and texture path it
  draws fully textured: the black T360 saw is gone. The cause was not looked for again.

## Changes

- `shop_room::shop_points`: each placement draws its own object's model, looping motion 0. SHOP_POINT_SUB stands in
  only when that model doesn't load (logged).

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| `perf-diag` release build | PASS |
| mu00 and bb01 with `KH2RW_TOUR_SHOP_POINT=400`, shot at 300 (`sp-area-mu00-s`, `sp-area-bb01-s`) | PASS. The Moogle floats under its red balloon at the placement, textured, with the Shop command offered. No stand-in was logged |
| The same with the old sub-object, for comparison (`shop487`, `shop4a1`) | The sub-object is the standing Moogle without a balloon |
| tt06 (`sp-area-tt06-s`) | Not a check of this: tt06's shop is a shopkeeper, not a shop point |
| A SHOP_POINT_LOW placement | NOT RUN: none was found in these rooms |
| Compared with the installed game | NOT RUN. The balloon's hard-edged light and shade patches were taken as the texture's own art |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Whether the class also shows its sub-object (0x487) somewhere is not traced. Only the placement's own model is
  drawn.
- The balloon's texture animation, if it has one, plays through the room's generic texture-animation path; it was not
  checked against the game.

## Verdict

PASS for the change: the field Moogle shop shows its own model, with the balloon.

## Next task

#164: the item shop's NEW badge, and the special item kinds' purchase side effects.

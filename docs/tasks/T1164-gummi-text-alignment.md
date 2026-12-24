# T1164 — The Gummi menu's texts are centred both ways, and the leave window's arrow (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: the world map's Gummi menu only; no gate moves. Prerequisites: T1157 (the leave window). Build identity: local
`main` at `a28a0b49` plus this change, Rust 1.99.0 Windows MSVC, a release build (another thread's uncommitted edits
were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated
at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_140275a40, FUN_140252b00, FUN_140270800, FUN_140270e80,
  FUN_140270f90, FUN_140271710, FUN_140271890 (and every caller's argument), FUN_1402514d0, FUN_1403aeed0,
  FUN_140278240;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\lw1` .. `lw9` (`wm.sh`, `gummi-menu.sav`,
  `KH2RW_GUMMI_KEYS`); `lw2` and `lw3` used a temporary debug print that is not in the change.

## What was left

T1157 left two faults in the leave window: the cursor arrow missing in some captures, and the Yes/No plates over the
text's second line.

## What the game does

- A Gummi menu item's text object is made with alignment 3 (FUN_140270800, FUN_140270e80, FUN_140271710).
  FUN_140271890 changes it; FUN_140278240 sets 0 on the mission screen's EX prompt (entry 0x263).
- FUN_1403aeed0 places a text by its alignment: 1 moves left by the width, 2 by half of it, 3 by half the width and
  up by half the height, 4 by half the width and up by the height, 5 up by the height. The height is the lines'
  heights and the spacing between them, rounded up to even.
- The leave window's cursor arrow turns about its horizontal axis: a 60-tick loop whose height passes through zero
  at tick 30. T1157's missing capture landed on that tick. Captures at ticks 15, 45 and 55 of the loop show it, with
  this change and without it.

## Changes

- `sprite_player::text_quads`: alignments 3, 4 and 5 as FUN_1403aeed0 places them.
- `gummi_menu`: items' texts use alignment 3; the EX prompt uses 0 (`Items::set_align`).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `lw7`: the leave window | PASS. The text sits above the plates, "Yes"/"No" are centred in them, and the banner and help texts are centred in their bars |
| `lw7` top rows, `lw9` mission screen | PASS for the row labels, description and help line centred; the EX prompt starts at its anchor |
| `lw5` / `lw6`: the arrow at loop ticks 15, 45, 55, with this build and T1157's | PASS. The arrow is drawn in both builds |
| Other menus' texts | unchanged: no other caller passes an alignment above 2 |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The EX prompt's place has no footage to compare against; its button glyph is still missing (open in #164).
- The height measure uses the rewrite's system-font line pitch, not the font's own measure routine.

## Verdict

PASS for the text placement in the Gummi menu; the arrow needed no change.

## Next

#164: the map's re-entry after Yes (entrance 13 and the route).

# T1167 — Enemy stealth: `obj_set_stealth` hides a model's parts and draws them as a coloured see-through (#163, #61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: area bosses whose scripts use stealth (B_BB110, B_LK120, B_BB120, B_EX370); no gate moves. Prerequisites: the
enemy script host (T262 onward), part colours (T305). Build identity: local `main` at `913a1f78` plus this change, Rust
1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change touches
none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_14042cbd0 / FUN_14042cc00 (1:194 / 1:195), FUN_1401a8990,
  FUN_1401a85e0, the model class's vtable at 0x1405b3e00 (+0x80 FUN_1401c2990, +0x88 FUN_1401c2760, +0x90
  FUN_1401c2430, +0xa0 FUN_1401d1730), FUN_1401a61e0, FUN_1401d0320, FUN_14019e060, FUN_1403b3200, FUN_14053eda0
  (6:60), and a search for every test of the model flag +0x14 bit 1;
- the script listings of B_BB110 and B_LK120;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\st1` .. `st7` (`story_step.sh`,
  `drive-bb05-darkthorn.json`, `--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1`); `st2` .. `st7` used temporary prints or
  a forced colour that are not in the change.

## What was left

#163 listed `obj_set_stealth` and `obj_reset_stealth` as traced but not built: they set or clear a flag on the model's
mesh groups, and what the renderer does with it was not known. The rewrite forwarded both as unhandled services.

## What the game does

- 1:194 / 1:195 reach the model through the object's draw object (+0x7b0): FUN_1401c2990 sets flag 4 in the group-flag
  byte of every mesh group whose part number (`word >> 6 & 0x1f`) is the argument, or of every group for -1;
  FUN_1401c2760 clears it. The draw object's +0x14 bit 1 is kept set while any group has the flag.
- The model's own draw (FUN_1401d0320) leaves out a group with the flag. With bit 1 set, FUN_1401a61e0 then calls the
  model's stealth draw (vtable +0xa0, FUN_1401d1730): each flagged group of a part whose alpha is not 0 is drawn
  without its texture, sampling a copy of the frame at the fragment's own screen place (the 0x341 transform: `x /
  width + 0.5 - 2048 / width`), coloured by the draw record's bytes +0x31..+0x33 and alpha 0x80.
- The object's draw record sits at +0x7b8 (FUN_1403b3200 builds it with FUN_14019e060, whose +0x30 dword is
  0x80808000), so the stealth colour is the object's +0x7e9..+0x7eb, 0x80 each until `obj_set_stealth_color` (6:60)
  writes it. With 0x80 the group shows exactly the frame behind it.
- B_BB110 (Dark Thorn, bb05 program 79) turns all its groups stealth in `battle_start` and its `stealth` act, at the
  first trigger of motion 231, and resets them when the chandelier strikes it (`chandelier_ref`), on reaction 583
  (`turn_revenge`), or on a blow-class finisher while not in revenge (`stealth_damage`). B_LK120 sets the colour 140,
  145, 155 before its stealth.

## Changes

- `enemy`: 1:194 and 1:195 set and clear a part mask on the object (`Sysobj::set_stealth`); the stealth colour starts
  at 0x80 each (it was 0). `stealth_tint` gives a part's colour while it is stealth.
- `visual::area_fog`: a `stealth` colour on the fog material. With w set the pipeline multiplies the target by the
  colour (blend Dst·Src, alpha kept) and the shader hands only that colour, taken to linear so the product matches the
  exe's gamma one.
- The enemy gallery: a part whose mesh group is stealth gets that colour and a blended pass, and is not drawn while its
  fade is 0.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p enemy -p visual -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `st1` / `st3`: bb05 program 79, 900 and 3000 ticks | PASS. 1:194 with -1 at the battle's start; Dark Thorn not drawn from then (the lock-on mark stays on it), no artefact; its HP still falls from hits |
| `st7`: the same with the colour forced to 48, 48, 128 (temporary) | PASS. A dark blue see-through silhouette of Dark Thorn over the room |
| Reveal (1:195) in a run | NOT RUN. The tour never drops the chandelier or takes reaction 583; its finisher lands while the patn table turns the reaction to 0 (pattern 1 on), so `stealth_damage` does not run |
| B_LK120, B_BB120, B_EX370 | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The game samples a copy of the frame; the rewrite multiplies the target where the group is drawn. Two flagged groups
  of one model that overlap are coloured twice here and once in the game, and anything drawn after the copy but
  behind the group differs.
- A colour above 0x80 brightens only on a floating-point target; an 8-bit target clamps the shader's colour to 1.
- Depth: the stealth group is drawn in the blended pass without depth writes; the game's state for it was not read.
- The second model of a draw object (the low-bit part numbers FUN_1401c2990 also walks) is not modelled.

## Verdict

PASS at run level for the stealth set and the draw; the reveal NOT RUN.

## Next

#163: run Dark Thorn's chandelier and reaction 583 to see 1:195; the stealth bosses B_LK120, B_BB120, B_EX370.

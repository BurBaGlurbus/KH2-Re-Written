# T1111 — The Gummi mission select's counters start where the game starts them (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the Gummi menu in the world map program; no gate moves. Prerequisites: T371 (mission select).
Build identity: local `main` at `cd5ad9ba` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in
a target folder outside the checkout (another thread's uncommitted edits were in the working tree; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only
read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g164a\` .. `g164f\`: FUN_1402777b0, FUN_1402775f0, FUN_140277a40, FUN_140277e30,
FUN_140271470, FUN_140192de0); the private layout notes `research\issues-20261102\gummi142\` (`lay\digits.txt`,
`lay\menuentry_dump.txt`); a generated save `%USERPROFILE%\kh2-issues-out\pass-20261202\gummi-menu.sav` (a New Game
image with records written for every route, checksum resealed); the runs `runs\gmA` (before), `gmB` and `gmC`.

## What T371 left

T371 inferred a counter's start: x0 = slots × the digit width, and each digit placed after subtracting its own width.
In its captures the rank letter overlapped the end of "COMPLETION RANK".

## What the game does

- FUN_140277a40 / FUN_1402777b0 place digit k at the running x, then subtract that digit's width (its current group's
  +0x1c, FUN_140271470 kind 0 → FUN_140192de0). So the ones digit stands at x0 itself, not one width left of it.
- FUN_140277e30 sets x0 per counter:
  - **rank:** one width (FUN_14026af00(2));
  - **the level's value:** width × the number of digits in the value (counted from 10 up), not × its slots;
  - **treasure share:** 3 widths.
- It places "%" at 3 widths plus the width FUN_140271470 gives for the "%" item just after opening it. Entry 0x1c0
  has only an appear group (79, +0x1c = 17) and no loop group. The rewrite read the loop group, found none, and took 0.
- The digit sprites are centred on their place (parts about −13..12), so the ones digit's place is its centre.

## Changes

- `visual::gummi_menu`:
  - `counter` takes its start in digit widths apart from its slots;
  - it places each digit before taking that digit's width off;
  - the level's value starts as many widths in as it has digits;
  - "%" is measured on its appear group when it has one.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p visual --all-targets --locked -- -D warnings`; `rustfmt --check` | PASS |
| `perf-diag` release build | PASS |
| `wm --load-image gummi-menu.sav --all-worlds --at 5458,-5300 --decide`, `KH2RW_GUMMI_KEYS=450:4,600:80,750:80`, before the change (`gmA`) | FAIL, as described: rank "B" over the "K" of COMPLETION RANK |
| The same after the change (`gmC`), captures 07-09 | PASS. The rank letter stands clear after COMPLETION RANK at all three levels ("B", "S+2", "S+6"). MEDAL LV 18, DESTROYED 37 and SCORE 123450 start after their labels. "42 %", "7 %" and "100 %" are spaced, with no overlap |
| Side by side with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- FUN_14026af00's return was not recovered by the decompiler. It is taken as the style's extra group's +0x1c, and for
  every style that equals the digit groups' +0x1c (15 or 17).
- The item's group just after opening is taken to be its appear group.
- `gmB` (the digit order fix alone) still read "%"'s width as 0 and drew it over the ones digit; `gmC` has both fixes.

## Verdict

PASS for the change: the counters' starts follow FUN_140277e30 and the rank letter no longer overlaps its label.

## Next task

#164's Gummi items: the 3D menu room, the notices and prizes, the pause menu, the leave window and retry.

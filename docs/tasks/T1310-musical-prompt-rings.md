# T1310: the musical prompts' countdown rings (#192)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #192 (Atlantica) |
| **Owner** | issues pass 2026-12-15 |
| **Prerequisites** | T1295, T1296, T1309 |
| **Build/source identity** | local main after 2320d426; KH2FM Steam PC exe, selected source validated at every run |

## Why

Each note prompt showed its ring, mark and button, but not the rings that count down to the note's target and mark
where the Good and Perfect presses start.

## What the executable does

- FUN_1402ddd10 adds three `dk::GAUGE_ONE` rings to the prompt (FUN_14017ed10, priority 0x9c4, hung on the prompt):
  the type's ring (0x5a, 0x5b, 0x5c, 0x5d for types 0, 1, 2/4, 3) at depth 100, 0x65 at 500 and 0x66 at 700. Their
  draws test depth GREATER (flags 0x70000: the GS TEST bits ZTE and ZTST 3).
- It also adds four `sa::CIRCLE_MASK_INPUT` masks, each a `dk::Ft4` and two `dk::Rect`s drawn with 0x32001 (alpha test
  never passes, depth written alone, depth test always): mask 0, a 100 × 100 square at depth 0; masks 3, 2, 1 at depth
  200, 600, 800, each a 64 × 64 square with its corner on the centre (pivot −32, −32). In the order they are added,
  each mask comes just before one ring: mask 3 before the type's ring, mask 2 before 0x65, mask 1 before 0x66.
- Each tick FUN_1402df280 sets the masks (FUN_1402de5b0) from p and the window (+0x1b70, q = window × 0.25):
  - the square turns by (90 / q) × (q + p) degrees (DAT_140623be0 90, DAT_1405b15b4 π/180); the corners are placed at
    `pos + R·corner` (the GS step DAT_1405b1394 is −16);
  - the rectangles cover the quadrants the square does not reach for that quarter (p < q, < 2q, < 3q, past it); in the
    last quarter a rectangle over the upper right goes back to depth 0 (FUN_1402df280 passes 0 as the fifth argument).
  - Together they leave the sector from straight up turning clockwise through p / window of a turn.
- FUN_1402deb20 feeds the prompt each tick: the window T − A (vtable +0x48), the Good stretch T − (T − W − 1)
  (+0x50 → mask 2), the same less 3 (+0x58 → mask 1), and the countdown max(0, window − (t − A)) (+0x60 → mask 3).

## What changed

- `visual::circle_mask`: `Mask` (the Gummi HUD's `CircleMask` or the new `SweepMask`), with the sweep's sector as
  wedges; `Ui2dFrame::push_masked` takes either.
- `visual::sprite_player`: `draw_with_ids` tags each draw with its sprite.
- `cutscene::musical`: each prompt gets its three rings, drawn under their masks' sweeps (`Rings::shares`).

## Evidence

- Run `r2a` (private, `kh2-issues-out/pass-20261215/runs`), `event --event lm:01:902 --autoplay`, captures at 1490,
  1500, 1510 and 2400. At 1510, Donald's Triangle prompt shows the green countdown ring most of the way round, the
  orange and yellow marks from straight up, the mark and the Y button. At 2400 two prompts show their rings.
- `cargo test -p visual --lib circle_mask` (the sweep's sector): PASS. `cargo build -p main --release --locked`: PASS.
  rustfmt on the touched files: PASS.

## Uncertainty

- [I] At one priority, the pieces are taken to draw in the order FUN_1402ddd10 adds them. If all masks drew before all
  rings, the type's ring would also hide under masks 1 and 2.
- [I] The sector stands for the masks' exact shapes inside the rings (radius 50); past the square's reach nothing is
  covered, as in the game.
- p past the window would turn the square into the first quadrant again in the game; here the sector stops at a full
  turn.
- The rings take no alpha from the prompt (as the T1296 pieces).
- No comparison with footage of the game was made.

## Verdict

PASS at build, unit and unattended-run level; a comparison with the game NOT RUN.

## Next

#192: the swim dash and the dolphin (no sender of messages 0x1a5 / 0x1a6 found yet).

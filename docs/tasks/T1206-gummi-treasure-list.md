# T1206 — The Gummi mission window's Treasure List (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("work on issues"). Gate: the Gummi
flight (#142); no gate moves. Prerequisites: T1175 (the mission window), T363 (prizes), T1199 (pause menu). Build
identity: local `main` at `bb85278b` plus this change, Rust 1.99.0 Windows MSVC, a release build (other threads'
uncommitted edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles and data dumps (read-only project copy, `research\issues-20261207\out\p35` .. `p48`):
  FUN_140238500, FUN_1402378a0, FUN_14020ff40, FUN_140211b20/b30/b40/b50, FUN_14023c500, FUN_14023b780,
  FUN_14023b7b0, FUN_14023b940, FUN_14023baf0, FUN_14023bf00, FUN_14023c080, FUN_14023c290, FUN_140208240,
  FUN_1402082e0, FUN_1402087c0, FUN_1402087e0, FUN_140209340, FUN_1402093c0, FUN_140211690, FUN_140211740,
  FUN_1403ae620, FUN_1401f9e50, FUN_1401f39c0/3a20/3a40/3a50/3f10/3f80, FUN_140192b00..e60, FUN_140207400,
  FUN_1402381c0; the floats at 0x1405b5550, 0x140623b9c, 0x140623a80, 0x1405b6310;
- `msg/us/gumi.bar` message 0x184b ("Treasure List") read with `message_dump`;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261207\runs\tr1` .. `tr3` (`gummi.sh`, route 1-1) and the save copy
  `tb.sav` (the 2026-12-04 Gummi save with treasure bits 0..95 set, `tools\tb.py`).

## What the game does

- While the mission window is up (gb::MENU_RESULT state 5, the ship idling), FUN_140238500 keeps a box on SEQD 7
  group 0x5c, then 0x5d, 0x55 right. It writes `0a 14  11 da ff 25 00  09 <Triangle glyph>  11 00 00 20 00  0a 0e`
  before message 0x184b and draws that at the box. Logical bit 0x1b (Triangle in pad mode 2) opens the Treasure
  List (FUN_14023c500) or closes it (FUN_14023b780), kept at the window's +0x169.
- The opening's state 2 (FUN_14020ff40) waits while the list is up (FUN_140211b30) and only Decide moves it on.
  The window's close (FUN_1402381c0) closes the list too.
- The list (DAT_14072c7c0, FUN_14023b940): opening plays 0xf372a. The treasure panel is group 0x6c, then 0x6d
  (0x72 / 0x73 on a level-1 record never cleared). Past a first flight the bonus panel is 0x6f, then 0x70 (EX:
  0xab / 0xac). Once the treasure panel's appear ends, a scroll track (0x76, or 0x77 on a first flight) and thumb
  (0x78) appear.
- FUN_14023bf00: the list is FUN_1402082e0(0) (the prize of slot 6) and then FUN_140208240(1..254) (treasure.bin
  rows of this route and level, by their stage place). Up and down on the ship's pad (bits 0x1c, 0x1d) move the
  first row shown, with 0xf3689 while the move stays inside the list. The thumb's height is min(1, 6 / count), and
  it travels (1 − height) × 155 by its share of the scroll. With six rows or fewer the exe divides 0 by 0 and puts it
  out of sight.
- FUN_14023c290: six rows from the panel's context plus its group's (+0x10, +0x14), a row the group's +0x1c apart.
  An obtained row (save bit, FUN_1402087c0, or found in this flight) gets the 0x74 mark at the context and
  FUN_140211690's text: the item kind's icon message (FUN_140209340, 0x467d..0x4681) and 18 px right the name
  (FUN_1402093c0). Others get as many "?" as the name has letters (FUN_140211740, FUN_1403ae620).
- FUN_14023c080: the prizes FUN_1402082e0(1..6) (slots 5..0) from the bottom row up, each named. An obtained one gets
  the 0x74 mark; the lowest one not obtained gets 0x7b at its text.
- FUN_14023baf0 (close, 0xf372b): the panels play 0x6b / 0x71 and 0x6e / 0xaa and everything else goes. The list
  ends when both panels have.

## Changes

- `visual::gummi_treasure`: the list (panels, track and thumb, scroll, marks, row texts, close) and `letters`.
- `visual::gummi_result`: `ResultPanel::treasure_label` lays the box with its two texts as the window is built.
- `gummi::goal::Opening::held`: state 2 waits while the list is up.
- `gummi_flight::hud`: loads treasure.bin, item.bin, the names, kind icons and label from gumi.bar, the font's icon
  plane, and each row's bit from the handed-over save. It toggles the list on Triangle while the window is up,
  closes it with the window, and draws it after the window. Log event `gummi_treasure_list`. Tour aid
  `KH2RW_GUMMI_TREASURE_KEYS=<tick>:<hex bits>,...` presses on the flight pad.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi -p visual -p main --no-deps --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| release build | PASS |
| `tr1`: no save, Triangle at 140, down twice, Triangle at 240 | PASS. The treasure panel alone ("?" rows, thumb at the top); the launch waits until the list closes (243) |
| `tr2`: the 2026-12-04 save (rank 4 record) | PASS. Both panels: the six rank prizes named with their rank letters, the 0x7b marker on the lowest; the two downs move the rows and thumb |
| `tr3`: `tb.sav` (bits 0..95) | PASS. Every rank prize and the first clear's prize (Gravity/G) marked and named; treasures with higher bits stay "?" |
| The list against the installed game | NOT RUN |

## Uncertainty

- [I] The treasure.bin route byte is the flight's route less one, as rank.bin's; the right rows came out for route 1.
- [I] The box's pen moves (`11`) are read as offsets from its context and `0a` as the size in pixels.
- [I] The ship pad's word +0x18 that the scroll reads is taken as the flight pad's presses.
- [I] The row texts use the panel's TextScale (15 when 0) and context colour; FUN_1401f9f40's colour argument
  (the context's +0x11c) is not decoded further.

## Not built

- The 0x79 marks for treasures found in this flight (DAT_140af5330) and the box's 0x7a part (DAT_140af4265, a prize
  given at the goal): both are after the flight, when the result panel's state 8 runs the same box, and state 8 is
  not built.

## Verdict

PASS at run level for the Treasure List from the opening's mission window; the comparison with the installed game
NOT RUN.

## Next

#142: the result's state 8 (the box after the flight, with the treasures found and prizes given); the ship's
comeback (state 5).

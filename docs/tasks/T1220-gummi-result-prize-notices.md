# T1220 — The Gummi result hands out the prizes a flight found (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1220
- Gate: the Gummi result panel; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1219 (the found list and `--gummi-found`), T1206, 235463a0 (item.bin's reader)
- Build/source identity: local `main` at `235463a0` plus this change; the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g2`
  (FUN_140239580); run `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\t142d*` (`wm.sh`, a copy of the
  pass's test save `tb.sav`)

## What the game does

FUN_140239580 runs gb::MENU_RESULT's columns. Its last part hands out the prizes:

- It starts at the result's frame 300 (DAT_140623bf8) once the rank's sprite is up, or with no rank at once (the
  columns end at DAT_140623bd4, 60).
- It walks FUN_1402082e0's arguments in the order DAT_140623d10 / DAT_1405b62f0 give (0..6, ended by -1). For each
  prize row on the flight's found list (FUN_1402087e0), the HUD's item window opens: the first clear's look
  (FUN_140233870) for the row of argument 0, else the prize look with the row's item (FUN_1402337d0). Sound 0xf372f
  plays and a 60-frame hold (0x42700000) starts before the next one. +0x1c4 (Decide) cuts the hold short.
- Past the last one, once the window is gone (FUN_1402338e0), +0x1c5 is set. That leads to state 8.

## Built

- `visual::gummi_menu::GummiData` keeps treasure.bin's rows whole and `gumibattle/item.bin`.
- The world map's result runs the hand-out (`gummi_run::Handout`) after the panel's tick. The notices are drawn
  with the panel, on the same sprite set's SEQD 8 (`visual::gummi_item_window`, T1219), with the item's kind icon
  and name from `msg/us/gumi.bar`.
- `ResultPanel::timer` gives the panel's frame.
- Decide on the finished panel closes it only once the hand-out is over.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p visual -p main --all-targets --no-deps -D warnings` | PASS |
| `t142d`: world map with `--gummi-result 1:1:0:12794:2:40:3:1:0`, `--gummi-found 0..63`, the test save, Decide at 1040 | PASS. The panel was done at 297. Prizes 0..6 went out at 512, 572, 632, 692, 752, 812, 872 (60 apart), each named. The hand-out ended at 993, once the last window had closed. Decide at 1040 closed the panel. The save write logged the found bits and a treasure share of 43.75 |
| Captures | PASS. At 560 the first clear's look (the blue bar) reads "OBTAINED, Gravity/G". At 700 the prize look (green) reads "Fira/G" in its appear |
| A real flight's found list through the hand-out | NOT RUN. Unattended flights don't hand back to the world map, so the found bits were given on the command line |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] Decide is taken on the frame it is pressed (the exe's +0x1c4 may stay set once pressed).
- [Not built] State 8 after the hand-out: the Treasure List box with the 0x79 marks for this flight's finds and
  the 0x7a part for a prize given at the goal. The panel still closes on Decide as before.

## Verdict

PASS at run level for the hand-out's order, timing, looks, names and its hold on the close. #142 stays open.

## Next

The result's state 8 box, and the ship's comeback (the opening's state 5).

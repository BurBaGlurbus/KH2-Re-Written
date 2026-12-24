# T1189 — The save and load screens' original look

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator, with four screenshots: the installed
game's save point menu (top rows, then the file list) and the rewrite's same two screens. Gate: none moves.
Prerequisites: the file menu (`save::menu`, `visual::file_menu`, survey S6), the camp's help, glove and LightCur
(T220 era), the shop's scroll bar. Build identity: local `main` at `3e43a277` plus this change, Rust 1.99.0 Windows
MSVC, a release build (other threads' uncommitted edits were in the working tree and in the build; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only
read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles and table dumps (project ghidra-kh2-c4): FUN_1402eb150, FUN_140306040, FUN_1402eb620,
  FUN_1402fb450, FUN_140324690, FUN_140321950, FUN_140323250, FUN_140322730, FUN_1402fa930, FUN_1402f8c90,
  FUN_1402f78d0 and the tables 0x1405ba3d0 .. 0x1405ba670, 0x1405bbb68 .. 0x1405bbbd8
  (`research\save-look-20261205\out`);
- the save.2ld dump (`research\save-20261016\out\save-2ld-dump.txt`);
- the runs `%USERPROFILE%\kh2-issues-out\savemenu-20261205\before` and `after` (`--save-point-tour`, captures 03 and
  05), and the owner's four screenshots in the project library.

## What differed

Top rows: an extra tab with dark, unreadable text; no place name, munny or time panel, help text or hand; the row
text sat about 26 units right of the original's and the rows were 34 apart instead of 26.

File list: the tab's text was dark; no list frame or scroll bar; the cards were 72 apart instead of 60, so the last
ran over the bottom panel; the card texts were grey, 40 units left and 7 down of the original's; the window wrapped
(slot 99 above slot 1) and the cursor always opened on the top row; no hand, help, place name, munny or time; the
world icon covered the slot number.

## What the game does

- Sequence 0 groups (save.2ld): tab 52/53/54 on the list screen only; LightCur and the tab's orb 15/16/17; hand
  11/12/13 parented to the cursor row; help 76/77 on layout elements 21/22/23 with element 22's (141, -80), green
  0x3cf03c on the save layout and orange 0x3cb4ff on the load layout; place name (Tz::LayMsg) on elements 70/71/72,
  right-aligned, the current place or message 0xce7b for the ending; munny panel 67/68/69 with digits from 28 and
  blank 19; time panel 73/74/75 with digits from 38 and the colon 48; list frame 82/83/84; scroll bar track 55/56/57
  and thumb 61-66 (99 slots, 4 shown).
- Row pitches are the entry groups' TextPositionX: 26 for the top rows (79), 60 for the cards (86).
- The card texts (FUN_140321950) are measured from the row's context, the number circle; the picture and icon are
  the row's children too.
- Cursor (FUN_1402f8c90 / FUN_1402f78d0): a slot below 4 opens with the window at the top and the cursor on that
  row, a later slot on the bottom row; the window moves only past the top or bottom row and never wraps on its own;
  past slot 99 goes to slot 1 on the top row, before slot 1 to slot 99 on the bottom row.

## Changes

- `save::menu`: `place_cursor` and `step_cursor` follow the window rules above; `window_start` no longer wraps.
- `visual::file_menu`: no tab on the top screen; white tab and row labels; pitches 26 and 60; hand and LightCur on
  the cursor row; the tab's orb; help on its layout element with the layout's colour, hidden under a question; place
  name, munny and time for the save point and ending (from the live state); list frame and scroll bar; card picture,
  icon and texts follow the row's context and alpha, size 14, orange.

## Checks

| Check | Result |
|---|---|
| `rustfmt` on the two touched files; `cargo clippy --locked -p visual -p save --all-targets -- -D warnings` | PASS |
| release build of `main` | PASS |
| `--save-point-tour` before/after (`test-room-tt-a9.json`), captures 03 (top rows) and 05/07 (list) against the owner's screenshots | PASS. Top rows: no tab, hand and orb on Save, rows 26 apart with the text where the original's is, place name right-aligned orange, munny/time panel, green help. List: white tab text with its orb, frame and scroll bar, four cards 60 apart above the bottom panel, orange texts from the number circle, picture beside the number, hand on the cursor card, help with the delete prompt |
| Unit tests | NOT RUN: no test in the trimmed suite covers the file menu, and none was added (project rule) |
| The title's Load list and the ending's save menu | NOT RUN |

## Uncertainty

- The card texts' orange is read from the owner's screenshot (empty slots) and the number circle's colour; a valid
  save's texts were not seen in the installed game.
- The place name's size (15) and the help and tab orb placement are not checked against a capture of the installed
  game beyond the owner's screenshots.
- Page up and page down move the window by four and stop at the ends; the exe's page rule was not traced.
- The time panel shows the time saved in the snapshot when the menu opened; the installed game's clock keeps running
  while the menu is open.

## Verdict

PASS for the save point's two screens in the test room. The title's Load list and the ending's menu were not run.

## Next task

A valid save card side by side with the installed game; the title's Load list.

# T1179 — Pence's map of the wonders: the world screen for signal 0x65 (`tt_my.2ld`, #189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: Twilight Town's Day 5 (#189); no gate moves. Prerequisites: the world
screens (T814, T1093, T1094), the story chain (T1169). Build identity: local `main` at `bb1e5918` plus this change,
Rust 1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_140315020, FUN_140315100, FUN_140314880, FUN_140314c90,
  FUN_140314610, FUN_140315410, and the tables at 0x1405bb780..0x1405bb830 (`issues-pass-20261204\out\my1` .. `my3`);
- the run `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\tmy1` (`room.sh`, `area-tt06-s.json`).

## What was left

Pence's talk (message 18970) ends with signal 0x65, which opens a world screen (FUN_140315020, layout `tt_my.2ld`).
The rewrite had no screen for it (T1169's note on #189).

## What the game does

- FUN_140315020 starts the task FUN_140315100: a five-row list moved by Left and Right with no wrap
  (FUN_1402f8eb0(list, 0x40, 0x80)), the layout `tt_my.2ld` at 0x7532 (scenes 0 in, 1 idle, 2 out), and a title LayMsg
  at 0x7533 anchored on the flat groups 0x26 / 0x28 / 0x27 (0x1405bb788). Its cursor comes back from the menu queue
  when there is one.
- FUN_140314880, once the layout reaches its idle scene (a press during the opening skips to it), lays a mark (SEQD 2
  group 0, idle 1) on each wonder's place whose menu flag is set (0x1405bb7e0: 0x21, 0x24, 0x23, 0x22; the fifth
  always). A place is the flat group for the layout's scene (0x1405bb7f8, by FUN_140300800 with the scenes
  0x1405bb780). The title takes the cursor's name (0x1405bb7a0, FUN_140315410).
- Decide on a row opens the text window (FUN_1402f74a0 on SEQD 2), in one of two forms (0x1405bb790: groups 6 / 8 / 7
  or 9 / 0xb / 0xa; the row picks one by 0x1405bb818), with the row's text: the found one when the row has its mark
  (0x1405bb7b8, five texts each). Deciding the row already shown does nothing. Deciding another restarts the window
  on its text.
- Moving the cursor (FUN_140314c90) closes the window (FUN_140314610), moves the glove (hand 0, SEQD 2 group 4) to the
  new place and changes the title. Cancel closes the window, or leaves when none is open. The list's −4 also leaves.
- Leaving plays the layout's out scene, closes the title and the window, and turns each mark to its out group 2. The
  screen gives no answer.

## Changes

- `visual::world_menu`: `WondersMenu` (`Kind::Wonders`, `Screen::Wonders`) and `wonders_messages`; signal 0x65 opens
  it.
- `test_room::world_menu_room`: the screen loads `tt_my.2ld` with the `tt` message bar.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `tmy1`: tt06, `KH2RW_TOUR_WORLD_MENU=200:65`, `KH2RW_TOUR_MENU_FLAGS=21,23`, `--party-camp-tour` keys Decide 330, Right 380, Decide 420, Cancel 470, Cancel 520, captures 320..540 | PASS. "Map of Wonders" opens at 200. At 320 three marks sit on their places (rows 0 and 2 by flag, the fifth always), the glove points at the first place and the title reads its name. Decide at 330 opens the window with the found text. Right at 380 moves the glove and title to the next place, and Decide at 420 shows that place's unfound text. Cancel at 470 closes the window, Cancel at 520 leaves, and the screen closes at 554 (answer 0). The sounds are decide, cursor, decide, back, back |
| Pence's own talk opening it in a story run | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The list's −4 result is taken as Start.
- The mark and window priorities (0x753d, 0x753c) are the other world screens' values, not read from FUN_1402f74a0.
- The window's text alignment uses its group's TextPositionX, as the carpet pages' prompt does. The window's +0x214
  (2) was not decoded.
- No opening sound was found for this screen. FUN_1402f6550(5) and FUN_1402f6520 were not read.

## Verdict

PASS at run level for the screen; the story run NOT RUN.

## Next

#189: Day 5's wonders script (`tt_mistery`) and what it raises for step 2158.

# T1100 — Space Paranoids' terminal: the Journal shortcut and the Light Cycle record (#196)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: menus (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T453 (the world screens), T1094
(the row screens' run recipe), the journal's Minigames page (its lists). Build identity: local `main` at `a8213cdb`
plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout
(another thread's uncommitted made-cutscene and player edits were in the working tree; this change touches none of
their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g196b\` .. `g196p\`: FUN_14030ff30, FUN_14030e9a0, FUN_14030f120, FUN_14030f4b0,
FUN_14030ecd0, FUN_14030fad0, FUN_1402f9440, FUN_1402f8d90, FUN_1402f6270 and the callback at 0x14030ff20,
FUN_1402e4930 / FUN_1402e4ec0 / FUN_1402e4f30, FUN_1402f3d70, FUN_14033b500, FUN_14033ad00, FUN_1402f5db0,
FUN_140166bd0 / FUN_140167470, the format string at 0x140619af0); the runs `%USERPROFILE%\kh2-issues-out\
pass-20261202\runs\tm1` .. `tm3` with their captures.

## What the game does

The terminal (`tr_tm.2ld`) adds two things while menu flag 9 is set:

- Once the Light Cycle's minigame record (10) has state 2 or more, or story flag 0x4837 is set:
  - the list takes Triangle (list key 0x200, which the list reads as -6);
  - a prompt sprite (layout groups 0x1f in, 0x20 out, 0x21 idle, priority 0x753b, centred) shows tr message 0x432
    ("Journal" with the button).
- A record line on groups 0x27 / 0x28 / 0x29, tag 100. Its text is:
  - when the record's state is 3, the value as "%d" followed by sys message 0xcb98 ("Points");
  - otherwise sys message 0xcb9b.
- The line's visibility (FUN_140166bd0 / FUN_140167470 on tag 100):
  - it is hidden at the open when the cursor is on row 0;
  - when the cursor moves, it shows on row 1 (Light Cycle) and hides elsewhere, except while row 1 is the
    alternative record (menu flag 0x44 set, 0x45 clear).
- Triangle (FUN_14030ecd0's -6), in order:
  - the decide sound (FUN_1402f6270 with the callback answering true for a negative code);
  - the list cursor is queued (FUN_1402e4ec0);
  - the journal kind is set to 3 (FUN_1402e4930);
  - menu queue mode 2 (FUN_14031ad20);
  - the curtain comes down with a callback that removes the terminal's sprites (FUN_14031adc0(FUN_14030fad0)).
- The journal (FUN_1402f3d70) opens kind 3 on state 0xb, the Minigames page of Notes, at the current world. Back goes
  to Notes as usual.
- When the journal closes, the terminal is built again from the queue (FUN_14030ff30):
  - the cursor is popped from the queue (FUN_1402e4e80);
  - the opening sound is stopped (FUN_14030fc70);
  - presses are held while the curtain lifts.

## Changes

- `visual::world_menu`:
  - `RowMenu` builds the prompt and the record line for tr under menu flag 9 and takes Triangle as above;
  - its `journal` field holds the cursor when Triangle asks for the journal;
  - `State::resume_cursor` restores the cursor on the way back, with no opening sound;
  - `sys_messages` names the two sys.bar texts, and `messages` includes 0x432.
- `world_menu_room`:
  - loads the sys texts and records 0..15, and reads story flag 0x4837;
  - runs the curtain while a screen is up, and holds presses under it;
  - on Triangle, opens the journal as kind 3 for the screen's world once the curtain covers;
  - when the journal closes, opens the screen again under the lifting curtain.
- `camp_menu`: a journal that a world screen opened returns to that screen, not the camp.
- `journal`: kind 3 starts on the Notes Minigames page.
- Tour hook `KH2RW_TOUR_RECORDS=<index>:<state>:<value>,...` sets minigame records for the screen and the journal it
  opens, for a run with no save behind it.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| tr02 (`test-room-tr02.json`): the terminal opened at 200 (`KH2RW_TOUR_WORLD_MENU=200:57`, `KH2RW_TOUR_MENU_FLAGS=8,9`, `KH2RW_TOUR_RECORDS=10:3:1234`), with keys from `--party-camp-tour` (`KH2RW_TOUR_KEYS`) | PASS, run `tm2`. The prompt "[F] Journal" sits in the pill at the top right. The record line is hidden on Research Lab (capture 320). Down at 330 shows "1234 Points" on the Light Cycle picture. Triangle at 400 plays the decide sound (401). The journal opens at 419 as kind 3, state 0xb. Cancel at 520 goes back to Notes. START at 600 closes the journal (617). The terminal reopens at 618, back on Light Cycle with the line shown and no opening sound (capture 700). Cancel at 760 closes it (791) |
| The journal's page in the same run with the record (`tm3`, capture 480) | PASS: the Minigames list shows "Light Cycle — 1234 Points" under the world header ("?????": the test room's journal has not opened Space Paranoids) |
| The first try without 0x432 in the loaded texts (`tm1`) | Showed an empty pill, fixed before `tm2` |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The prompt's and the line's text flags (+0x1f1 = 1, +0x108 bit 8) were not mapped; the texts are drawn centred
  with the rows' text settings.
- The digits use the journal's number encoding (`encode_number`), as its Minigames rows do. The exe writes "%d" into
  the message buffer.
- The journal's top bars were empty on the Minigames page opened directly. Whether the game fills them on this path
  was not checked.
- A save's records come from the test room's save: no real Light Cycle record was played.

## Verdict

PASS for the change: the terminal's Journal shortcut and Light Cycle record line work in a room run.

## Next task

#196's last item: the soldier model on the Land of Dragons missions screen.

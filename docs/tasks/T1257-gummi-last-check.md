# T1257: The Gummi menu's last check before the flight (#142, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1257
- Gate: the Gummi menu's screens; no gate moves
- Owner: Claude for burba, 2026-12-11 (issues pass; after T1256)
- Prerequisites: T1256
- Build/source identity: local `main` at `ba8879bf` plus this change; the release `KH2RW.exe` built from it on
  2026-12-11; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out\g131`..`g134`
  and `issues-20261102\gummi142\scr2`:
  - FUN_14024ffb0 (gm::LASTCHECK's frame), FUN_14024feb0, FUN_140250270, FUN_14024fe00;
  - the selector gm::GUMIMENU_SELECTOR (FUN_1402745e0, FUN_1402746d0, FUN_140274b00, FUN_140274850,
    FUN_140274ab0, FUN_140274a20);
  - FUN_140252e50 (scene changes; its name table at 0x140735c90), FUN_1402434d0 (the state stack), FUN_140271c50;
  - DAT_140623b20 = 2.0, DAT_1405b18f8 = 1000.0;
  - the `gumimenu.bar` transitions: body → lastcheck 29, lastcheck → body 25 then 21, and none to "none".

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\ship4`, `ship5` (scratch save `ships.sav`, as T1256).

## What the game does

- Ship select's decide goes to the last check (scene "lastcheck").
- The flags DAT_140afc0c4 track the steps:
  - bit 1: the answers are up;
  - bit 0: START was taken;
  - bit 3: take off.
- Cancel works only 2 seconds after the screen opens (`clock()` against DAT_140623b20).
- First, decide stops the menu's voices (FUN_140271c50) and brings up the selector's two rows:
  - LASTCHECK_START (0x31, value 0, text 0x4038);
  - LASTCHECK_BACK (0x32, value 1, text 0x4039).

  START is selected, and the rows set no help text (-1).
- The selector (FUN_140274850):
  - decide returns 0 and cancel returns 1, each with its sound;
  - a move wraps only on a fresh press.
- START (value 0):
  - the scene goes to "none" (FUN_140252e50 with 0xd), which hides the layout, and the rows close;
  - the next decide stops the voices and sets bit 3, and the flight starts.
- BACK, or cancel, once the 2 seconds have passed: back to ship select (FUN_1402434d0). Its open plays
  lastcheck → body and keeps the page and cell.

## Built

- `gummi::menu::ship::LAST_CHECK_ROWS` and `LAST_CHECK_CANCEL_FRAMES`. The 2 seconds are taken as 120 frames at
  60 per second.
- `visual::gummi_menu`: `Screen::LastCheck` with its three phases (wait, answers, launch).
  - Ship select's decide leads there instead of to the flight.
  - BACK and cancel reopen ship select on the cell kept.

## Checks

| Check | Result |
|---|---|
| `cargo fmt` (touched files), `cargo clippy -p gummi -p visual --all-targets --no-deps -D warnings` | PASS |
| `ship4`: last check, cancel at 30 frames (ignored), answers, move, BACK (back to ship select), in again, START, decide | PASS at run level. The flight starts with the chosen ship (`Plans([37, -1, -1])`) |
| `ship5`: answers held across captures | PASS at run level. Start (selected, yellow) and Abort plates are drawn on their layout lines |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [Not built]:
  - FUN_14027b450's object (FUN_140292f60 with 25000);
  - whatever the game shows behind the last check (the rewrite's screen is black there);
  - the voices FUN_140271c50 stops.
- The 2 seconds are real time in the game (`clock()`). The rewrite counts frames.
- What the game shows while it waits for the take-off decide after START is not traced. The rewrite shows only the
  help window.

## Verdict

PASS at run level for the last check's steps and answers. #142 and #164 stay open for the items above, the items
left in T1256, and a check against the installed game.

## Next

The ship's preview, and the stats boxes, on ship select and the last check.

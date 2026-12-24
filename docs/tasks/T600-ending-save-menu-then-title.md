# T600 — The ending's Save: the wipe, the save list, then the title with the Theater

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #180. Gate: development of the
ending flow; no final gate is inferred. Prerequisites: T500 (ending, Theater), T595 (the ending's questions, the
fight-to-Save chain), T433 (one window). Build identity: detached worktree from local `main` `ea00f8d5` (first
pass), then `82e63c3b` (second pass), package 0.1.2, release build of `main`. Source: the selected Steam KH2FM
build (Steam build 15194255), validated by every part of each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t600\`
(decompiles `out\d1`..`out\d9`, dumps `out\dd1.txt`, `out\dd2.txt`, refs `out\r1.txt`, `out\r2.txt`, logs
`logs\`; plain Ghidra 12.1.4 headless on a read-only project copy `ghidra-kh2-t600`, no MCP). Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t600\` (`run-chain.ps1` / `chain1\` first pass,
`run-chain2.ps1` / `chain2\` second pass, `control1\`, `real-saves-backup\`).

## What the executable does

- **The menu queue.** T500 read the ending's Save as "the save menu over the title"; it is not.
  `FUN_14031ad20(4, 10)` sets the next game mode to 4 and the one after to 10. The wipe task (FUN_14031aac0) moves
  the queue when a mode ends. Modes map to menu rows through 0x1405b1510 (FUN_140151420): mode 4 is row 2, a save
  menu (FUN_1402eaea0); mode 10 is row 0x0f, the ending itself (FUN_14031b960). FUN_1402f3d70 (row 4 / mode 2) is
  the camp menu, which T500 had named as the save menu.
- **The ending's save menu.** FUN_1402eaea0 differs from the field save menu (row 1, FUN_1402eae10) only in
  setting DAT_140bee0c1 = 1. Its setup (FUN_1402eb150) then:
  - starts in phase 1, which goes straight on to the Save list, so there is no Save / Title Screen top menu;
  - sets the tab to "Save" (0x8a7e, FUN_140323c60);
  - puts "Battle Report" (0xce7b) in the header text (LayMsg 0x7558).

  FUN_140322200(0x13) is set by both rows, so it does not tell them apart.
- **Leaving the list.** In the Save list (FUN_1402e91d0), back leaves the menu when DAT_140bee0c1 is set; the
  field menu goes back to its top menu instead. The queue then opens mode 10, the ending, "wiped": no second clear,
  End_Piano still playing, the screen straight in its hold state.
- **A finished save ends the game.** After a save, FUN_1402e8930 answers 0x18 instead of 0xc (the list). Phase
  0x18 fades the screen (kind 0xf), fades the stream over 0x3c, and makes game request 3 with `FUN_14031ad20(-1)`.
  That goes to the title and clears the queued ending.
  - The first pass missed this and went back to the ending after a save.
- **The wipe.**
  - It is a sprite at priority 0x7554 on menu file slot 0, `pause.2ld` (FUN_1402e3dc0's table at 0x140742c80),
    sequence 0, image 0. FUN_14031adc0 plays group 5, then 1 (the cover, held).
  - Its callback (FUN_14031bc50) runs on reaching group 1. It takes the ending's sprites out, and the save menu
    (priorities from 0x7557 up) draws over the held cover.
  - On the way back, FUN_14031c410 calls FUN_14031a690: group 4, with no group after it. Its callback runs once the
    sprite is gone and clears DAT_140bef414, the ending's input lock.
- **The clear and the Theater.** The clear is written when the ending opens (FUN_14039ac40 in FUN_14031b960). The
  title reads the Theater row when its task starts (FUN_1402b4f00 clears DAT_140b0d54d; FUN_1402b4590 sets it).

## Changes

- `save::menu`: `Kind::Ending` opens on the Save list; back from the list closes the menu.
- `main::ending`:
  - The clear is written when the ending opens.
  - The OK of Save plays the wipe in (group 5, then 1) and opens the save list once it covers, over black and the
    held wipe. End_Piano keeps playing.
  - A finished save closes the menu, fades the stream and goes to the title. Back from the list plays the wipe out
    (group 4), and input waits until the wipe is gone.
  - End Game's Yes goes to the title. The title comes from the game's hand-over flow; failing that, from
    `--then-title <config>`; failing that, a `kh2fm-handoff Title` line for the developer list.
  - Input runs through `visual::controller::Pad`, so the save list repeats held up and down. Autoplay keys take
    `up` and `down`.
- `main::title`: `--save-clear` (the old save-menu-over-the-title path) is removed. `title_start` logs whether the
  Theater row shows.
- `main::save_files`: `KH2RW_SAVE_DIR=<folder>` [test aid] puts the rewrite's save container and `handoff.sav` in
  that folder, starting empty (the original game's file is not read). The title and the ending use it for
  unattended file menus.

## Runs (one process, one window)

Both start at the eh_event_140 event, not the fight (T595 `fight5` already ran the fight into Save):
`KH2RW.exe event <root> <manifest> --event eh:20:140 --ending --ending-queue es:0:995|es:0:998 --journal 0
--autoplay <dir> --captures 10,100`. Env:
- `KH2RW_SAVE_DIR=<run>\saves`, seeded with T595 fight5's `handoff-after.sav` as the hand-over image; the save
  container starts empty.
- `KH2RW_CHAIN=1`, `KH2RW_EVENT_SKIP_AT=120`, `KH2RW_TRACE`.
- `KH2RW_CHAIN_ARGS_ENDING`: autoplay keys from tick 1280, captures, `--then-title title-01.json`, and
  `--quit-at 2600` as a guard.
- `KH2RW_CHAIN_ARGS_TITLE`: `--autoplay-theater`, `--log`.

`chain2` (second pass, 74 s, exit 0) uses the keys decide, decide, none, none, back, none, none, decide, decide,
none, none, decide. In order: Save → OK → wipe → save list → back → wipe out → report → Save → OK → wipe → save
list → save in slot 0 → title. `chain1` was the first pass's flow.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS (1,670 passed, 0 failed, with the new `the_ending_menu_opens_on_the_save_list_and_back_leaves`; the known-flaky `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` passed this time) |
| Smoke `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| One process (`chain2\trace.txt`) | PASS: one pid (31080) from `process_start event` to `first_frame title`. Parts: event 140, 995, 998 (`ena`), ending, title |
| Wipe in (`chain2\ending-cap\e1350`, `run.err`) | PASS: starts at tick 1338 when the OK box has closed; the screen darkens; covered at 1356 (18 ticks) |
| First screen (`e1370`, `e1420`) | PASS: the Save list at once, tab "Save", no top menu; cards appear over the held wipe |
| Back from the list, wipe out, input wait (`e1450`..`e1540`) | PASS: menu closed at 1457; wipe out 1457–1475 (`e1470` part dark); the report held as it was; the next press (1560) is taken. No press fell inside the 18 lock ticks, so the lock itself was not hit in a run |
| Save the clear, then the title (`e1660`..`e1745`; the part ended before the `e1775` capture) | PASS: list again at 1636; "Saving data to PC" at 1745; saved in slot 0 at 1749; menu closed and the title at 1766, not the ending; `chain2\saves\KHIIFM_WW.png` written |
| Title shows the result (`chain2\title.jsonl`, `title-cap`) | PASS: `"theater":true`; state `Theater` at 780; the chapter list captured |
| Control, empty save folder (`control1`) | PASS: `"theater":false`; the same presses land on BACK |
| Real saves untouched | PASS: `%LOCALAPPDATA%\KH2FinalRewrite\saves\handoff.sav` had the same SHA-256 before and after both runs (copy in `real-saves-backup`); no container there; the Steam folder only read |
| End Game → Yes → title | PASS in `chain1` (first pass, tick 1738); not rerun |
| The eh20 fight in the same run | NOT RUN (T595 `fight5` covers fight → Save) |
| By hand, or against the installed game | NOT RUN |

## Uncertainty

- The header text "Battle Report" (0xce7b) is not shown. The rewrite's file menu does not draw the header text
  (LayMsg 0x7558) in any mode, field saves included.
- The wipe's art was taken from `pause.2ld` groups 5 / 1 / 4 as the exe names them. In captures it reads as a full
  dark cover. It was not compared with the game.
- The ending's sprites are hidden once the wipe covers. Their out-animation (vtable +0x20) is not played; it runs
  under the cover.
- After a save, the screen fade of kind 0xf is left to the host's loading fade. The stream fades over 1 s (0x3c).
- The save shows LV 1 / 0 munny / 0:00, the values in T595's tour image.
- The Theater unlock reads the files on disk, not the original's system record (T500).

## Verdict

PASS for the change. In one unattended run in one window:
- the ending's Save plays the wipe in and opens the save list at once;
- back plays the wipe out, and input waits for it;
- Save again writes the clear and goes to the title, which shows THEATER from it.

Both the wipe and the first screen follow the traced code. No hand play and no side-by-side.

## Next

#180: a side-by-side with the installed game. The file menu's header text (LayMsg 0x7558) is open for every save
menu.

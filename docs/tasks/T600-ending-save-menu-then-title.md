# T600 — The ending's save menu, back to the ending, then the title with the Theater

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #180. Gate: development of the
ending flow; no final gate is inferred. Prerequisites: T500 (ending, Theater), T595 (the ending's questions, the
fight-to-Save chain), T433 (one window). Build identity: detached worktree from local `main` `ea00f8d5`, package
0.1.2, release build of `main`. Source: the selected Steam KH2FM build (Steam build 15194255), validated by every
part of each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t600\`
(decompiles `out\d1`..`out\d4`, table dump `out\dd1.txt`, logs `logs\`; plain Ghidra 12.1.4 headless on a
read-only project copy `ghidra-kh2-t600`, no MCP). Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t600\`
(`run-chain.ps1`, `chain1\`, `control1\`, `real-saves-backup\`).

## What the executable does

- T500 read the ending's Save as "the save menu over the title". The menu queue says otherwise. `FUN_14031ad20(4,
  10)` sets the next game mode to 4 and the one after to 10; the wipe task (FUN_14031aac0) moves the queue when a
  mode ends. Modes map to menu rows through 0x1405b1510 (FUN_140151420): mode 4 is row 2, the save menu
  (FUN_1402eaea0); mode 10 is row 0x0f, the ending itself (FUN_14031b960). (FUN_1402f3d70, row 4 / mode 2, is the
  camp menu; T500 named it as the save menu.)
- So Save opens the save menu, and leaving it opens the ending again. On that second entry the wipe sprite is live,
  so FUN_14031b960 takes the "wiped" path: no second clear, no second End_Piano (the first keeps playing, since the
  ending's exit with DAT_140bef410 = 1 does not stop it), the screen straight in its hold state.
- The save menu's Title Screen (FUN_1402e9060) and its phase 0x18 do game request 3 and `FUN_14031ad20(-1)`: the
  title, and the queued ending is cleared. No other save-menu path writes the queue.
- The clear is written when the ending opens (FUN_14039ac40 in FUN_14031b960), not at Save. The title reads the
  Theater row when its task starts (FUN_1402b4f00 clears DAT_140b0d54d; FUN_1402b4590 sets it).

## Changes

- `main::ending`: the clear is written at open. Save (OK) opens the save menu (`save.2ld` layout 0, Save / Title
  Screen) over black, End_Piano still playing. Closing it brings the report back as it was. Title Screen, or End
  Game's Yes, goes to the title. The title comes from the game's hand-over flow; failing that, from a new
  `--then-title <config>` (as the event part already does); failing that, a `kh2fm-handoff Title` line for the
  developer list. Autoplay keys now also take `up` and `down`.
- `main::title`: `--save-clear` (the old save-menu-over-the-title path) is removed. `title_start` in the log now
  says whether the Theater row shows.
- `main::save_files`: `KH2RW_SAVE_DIR=<folder>` [test aid] puts the rewrite's save container and `handoff.sav` in
  that folder, starting empty (the original game's file is not read). `unattended_backend` gives an unattended
  file menu that store when it is named, else the old in-memory saves. The title and the ending both use it.

## Run (one process, one window)

`run-chain.ps1 chain1` started at the eh_event_140 event (not the fight, which T595 `fight5` already ran into
Save):
`KH2RW.exe event <root> <manifest> --event eh:20:140 --ending --ending-queue es:0:995|es:0:998 --journal 0
--autoplay <dir> --captures 10,100`. Env: `KH2RW_SAVE_DIR=chain1\saves` (seeded with T595 fight5's
`handoff-after.sav` as the hand-over image; the container starts empty), `KH2RW_CHAIN=1`,
`KH2RW_EVENT_SKIP_AT=120`, `KH2RW_TRACE`, `KH2RW_CHAIN_ARGS_ENDING` (autoplay from 1280: decide, decide, none,
decide, decide, none, back, back, none, back, left, decide; seven captures; `--then-title title-01.json`;
`--quit-at 2600` as a guard) and `KH2RW_CHAIN_ARGS_TITLE` (`--autoplay-theater`, `--log`). 72 s, exit 0.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS (1,669 passed, 0 failed; the known-flaky `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` passed this time) |
| Smoke `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| One process through every part (`chain1\trace.txt`) | PASS: pid 4968 from `process_start event` to `first_frame title`. Parts: event 140, event 995, event 998 (`ena`), ending, title |
| Save → save menu with the clear (`ending-cap\e1390`..`e1500`, `run.err`) | PASS: menu opens at tick 1338 (Save / Title Screen); slot 0 saved at 1469; the list shows file 01 at "The Altar of Naught" (eh18). The container `chain1\saves\KHIIFM_WW.png` is written |
| Back to the ending (`e1620`) | PASS: back at tick 1577, report and picture held, hint shown, input taken |
| End Game → Yes → title (`e1700`, `run.err`) | PASS: Yes at tick 1738; the title part starts in the same window |
| Title shows the result (`title.jsonl`, `title-cap\title-00`) | PASS: `title_start` with `"theater":true`; the plan's second Down lands on THEATER (state `Theater` at 780); the Theater's chapter list captured |
| Control, empty save folder (`control1`) | PASS: `"theater":false`; the same presses land on BACK |
| Real saves untouched | PASS: `%LOCALAPPDATA%\KH2FinalRewrite\saves\handoff.sav` had the same SHA-256 before and after (copy in `real-saves-backup`); there was no container there; the Steam folder was only read |
| The save menu's Title Screen row from the ending | NOT RUN (the code path is the room's: `ReturnToTitle`) |
| The eh20 fight in the same run | NOT RUN (T595 `fight5` covers fight → Save; this run starts at eh_event_140) |
| By hand, or against the installed game | NOT RUN |

## Uncertainty

- The wipe between the ending and the save menu (sprite 0x7554, FUN_14031a690) is not ported. Input on the second
  entry is taken at once; the exe waits for the wipe (DAT_140bef414).
- Which save-menu layout the exe uses here, and what FUN_140322200(0x13) picks as its first screen, are not traced.
  It uses the field save point's (layout 0, Save / Title Screen).
- In the ending's save menu, up and down step once per press (no hold repeat).
- The save shows LV 1 / 0 munny / 0:00 because T595's tour image has those values. The image was not checked
  further.
- The Theater unlock still reads the files on disk, not the original's system record (T500).

## Verdict

PASS for the change. In one unattended run, the ending's Save opens the save menu, which writes the clear. Closing
the menu returns to the ending; End Game hands over to the title in the same window, and the title shows THEATER
from the saved clear. The flow follows the menu queue traced here, not T500's guess. No hand play and no
side-by-side.

## Next

#180: a side-by-side of the ending → save menu → ending → title against the installed game; the wipe (0x7554); the
save menu's first screen in this mode (FUN_140322200(0x13)).

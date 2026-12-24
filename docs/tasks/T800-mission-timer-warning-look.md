# T800 — The mission timer's warning look (#174, #175)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T800 |
| **Gate** | G-HUD (mission widgets), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25) |
| **Prerequisites** | T554 (the mission timer and its readout), T615 (the stopwatch), T701 (the widgets' warning slots) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\` (the YS::MISSION_TIMER vtable dump) and the earlier decompiles in `research\decomp-guided-20261114\t701\d\vt\` (FUN_1403fa560, FUN_1403a4620, FUN_14018d830) and `research\duel-ui-20261029\out\d5`, `d7` (FUN_14017aef0, FUN_14018d0e0, FUN_14018d140, FUN_14018d1b0). Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\`.

## What the original does

- The mission timer's warning slot (YS::MISSION_TIMER vtable +0x20, FUN_1403fa560) calls FUN_14017aef0 whenever the widget has its readout, before it looks at bit 3. FUN_14017aef0 hands the clock's readout (DAT_140abe820, a dk::TIMER) to FUN_14018d0e0 when it is alive.
- FUN_14018d0e0 sets the readout's frame sprite (+0x160) to group 0 and its label sprite (+0x358) to group 6. The usual look is groups 3 and 9 (FUN_14018d1b0 makes them, or sets them again when the readout is already up).
- The warning's off slot (FUN_1403a4620) only clears bit 3; nothing puts the look back but the next show of the timer (FUN_1403f9ec0 -> FUN_14017b8a0 -> FUN_14018d1b0).
- The stopwatch's readout is a dk::TIMER of its own and is never reached by FUN_14017aef0.
- The timer's warning sound stays 0 (T701), so the warning itself is silent. The installed scripts that call 4:47 (`trap_mission_warning_timer`) are the Twilight Town jobs (TT06_LETTER_02, TT06_BAGGAGE_02, TT07_WORM_02), the Mushroom XIII mission TT36_KINOKO_SAI, CA02_SKATE_01 and PO09_MS401_FREE. In the letter job it marks a new best time: on the end signal (123) the script pauses the timer, and when `trap_score_update` takes the time as a record it calls 4:47 and plays system sound 10.

## Changes

- `enemy::world::Timer::warn_looks`: counts the warning slot's calls (4:47 for timer 0), as FUN_1403fa560 calls FUN_14017aef0 each time.
- `visual::mission_timer`: `WARN_FRAME` (0) and `WARN_LABEL` (6); `quads_at` takes the frames since the warning look was set and draws those groups from their first frame. A sheet without group 6 keeps its usual look.
- `test_room::mission_readout`: the clock's readout takes the look when the count moves after it was shown (a show sets the usual look, so earlier calls do not reach it), logs `mission_timer_warning_look`, and keeps the look until the readout is made again. The stopwatch's readout never takes it.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p visual -p enemy --locked` | PASS |
| TT06_LETTER_02 (`t615-tt06-letter.json`, tt06 program 195, `--autoplay`, `KH2RW_TOUR_SIGNAL=300:123`) | PASS: signal 123 at tick 300, the script's 4:47 at 301 (`mission_timer_warning_look`); captures at 280 and 330 show the label going from TIME to NEW RECORD (group 6), the clock held at 00'05"01 |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] FUN_14016b270 is taken to start the new group's player from its first frame (the look's age starts at 0 on each call).
- [U] Groups 0 and 6 were seen only in the letter job's sheet (group 6 reads NEW RECORD); the other sheets and the frame's group 0 were not compared with the installed game.
- Seen in passing, not from this change: in that run the mission start banner's GO! was still on screen at tick 330.
- [I] A warning call on the frame the readout is shown is dropped (the show wins).

## Verdict

PASS for the trace and the change; installed-game comparison NOT RUN, so no gate passes.

## Next

The counts' and the combo counter's warning look on dk::COUNTER (FUN_14018bd60 / FUN_14018c4a0), the other half of T701's open look.

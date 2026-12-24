# T830 — Game Settings' Button Calibration (CPadCalibration) and a per-pad remap (#188)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T830 |
| **Gate** | G-UI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 14) |
| **Prerequisites** | T827 (Game Settings' Display Resolution), T256 (PC controls) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125i` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\`:
- `t188\pad-calibration-spec.md` (the page's states, tables and messages);
- `t174\out\r14a.txt`, `r14c.txt` (references to the class and its ctor), `r14b` (FUN_14051cff0, FUN_14051d6b0), `r14d` (FUN_1404ed550.. the sheet loader), `r14e.txt` (tables 0x140783360 / 0x1407833d0), `r14f.txt` (FUN_14051ddb0's listing).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\cal-run`, `cal-run2` (with their `.jsonl` logs and the settings files `cal-settings*.json`).

## What the original does

- The Gamepad page's Button Calibration row opens `SettingMenu::CPadCalibration` (ctor FUN_14051cff0, update FUN_14051de80) on `calibration.l2d` layout 1.
- States: make the layout and wait 16 frames; settle 10 frames; wait for any button on any pad; ask for each of 22 functions in turn (table 0x1407833d0: both sticks' four directions, the D-pad, the face buttons, L1/L2/R1/R2, Select and Start), with "n / 22" and the function's part of the pad picture lit (table 0x140783360, FUN_14051ddb0).
- A press already given to another function shows a caution for 120 frames with se #5. Cancel steps back one function (from the first, back to the pad wait).
- At the end it asks to keep the map: decide saves it, cancel starts over. Then it closes over 30 frames.
- A pad gone for 150 frames (DAT_1405b5578) shows the lost-pad caution and goes back to the pad wait.
- The map is kept per generic pad and applied as the device is read (FUN_140104d10 / FUN_140506610).

## Changes

- `main::game_settings::calibration`: the page, its phases and its draw (nodes 1, 2, 10, 20, 30, 40/41, 60/61 and the lit parts, 100/101, with the parents the layout gives). The test aid `KH2RW_CALIBRATION=<tick>:b<code>|a<axis>+|-,...` feeds scripted presses.
- The Gamepad page's row 2 opens it (it played Refused before). The settings input carries the pads' names.
- `collection_menu` loads `calibration.l2d` as `Sheet::Calibration`.
- `visual::pad_map`: a map is a pad's name and the raw button or axis direction behind each PADDATA element. `input::read_devices` reads a pad through its map when one is kept for its name; otherwise the standard mapping runs.
- The settings file keeps `pad_maps`; the settings room hands them to the device read.
- `data` bin `l2d_probe`: lists a settings-menu layout's nodes (ids, parents, places, message ids; numbers only).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p visual -p data --all-targets --locked -- -D warnings` | PASS |
| Scripted run `cal-run` | PASS. Pad picked at 260, the 22 functions named, a repeated press at 290 refused with the caution, saved with 22 inputs, closed at 610. |
| Scripted run `cal-run2` (node parents fixed) | PASS. 22 named, `calibration_saved` with 22 inputs at 580, closed at 609. The capture shows the centred window, "Follow the on-screen prompts.", the pad picture with the left stick's down arrow lit, "2 / 22" and Undo. |
| A real pad: capture, then play with the map applied | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The exe keeps maps per generic pad (DirectInput); Bevy names pads through gilrs, so the rewrite keys them by that name. Pads that Bevy already maps as standard controllers can still be calibrated; the map then replaces the standard mapping for that pad.
- [U] Triggers read as axes on some pads; a trigger named as a button uses its button value.
- No real pad was used.

## Verdict

PASS for the page and the remap layer in scripted runs. The real-pad check is NOT RUN.

## Next

burba tries Button Calibration with a pad and plays with the map.

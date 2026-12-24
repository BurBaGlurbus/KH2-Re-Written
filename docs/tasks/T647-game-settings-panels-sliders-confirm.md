# T647 — Game Settings: Frame Rate and Confirm rows, the choice panels, the slider edits, the countdown question, the first run's Yes / No

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for GitHub issue #188 (requested by burba). Gate: PC settings;
no final gate is inferred. Prerequisites: T521 (the overlay), T611 (the pages' own layouts), T630 (title, first
run, lists). Build identity: detached worktree from local `main` `ef801897` plus this change, package 0.1.2, Rust
1.99.0 Windows MSVC. Source: the selected Steam KH2FM build (Steam build 15194255) and the collection's
`Image/SettingMenu` package, validated each run; the install and the player's own `config1525.dat` were only read
(a copy of the latter, made for T611, is the measuring runs' config copy).

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t647\`
(Ghidra outputs `out\c1`..`c4` decompiles, `s1` disassembly, `d1.txt` / `d2.txt` data, `win_count-dump.txt` from a
temporary ignored test that was removed), plain headless Ghidra 12.1.4 on the read-only project copy
`ghidra-kh2-t599` via `gh.cmd` there, no MCP; T630's decompiles (`t630\out\b1`..`b4`) were reread. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t647\` (`a1`, `a2`, `a3` title runs: logs, captures, settings
files, `config-copy.dat` against `config-copy-before.dat`, contact sheets `sheet-a1-*.png`, `sheet-a2-0..3.png`,
`sheet-a3.png`; `run-title.ps1`, `sheet.py`; `test-out*.txt`).

## What the executable does

- **CDisplayMenu** (FUN_140508ec0) has six rows: Screen Mode, Display Resolution, Frame Rate, Refresh Rate, Display
  Brightness, Colorblind. Decide opens CScreenMode, CResolution (refused in Borderless), CFrameRate, CVSyncMode,
  CBrightness, CColorBlindness; the list's rows go to anim 5 (chosen) / 3 meanwhile.
- **The choice panels** CScreenMode (FUN_140516a70), CFrameRate (FUN_140519130), CVSyncMode (FUN_140519cc0) and
  COkButton (FUN_14051bac0) are built like CKeyboardType: layout 250 in anim 1 with rows of layout 850 (900 for
  COkButton) at nodes 261.., anim 4 on the cursor, the check on the stored value, a light cursor at row + (265, -5)
  placed without a glide, and the description set to the panel's help (0x330e01 / 03 / 04; COkButton
  DAT_140783310 by icon type and row). Decide on the stored value does nothing; another plays se7777 #2, writes the
  record (+4 mode, +0xa frame rate, +0xe V-Sync, +0x1e Confirm), applies it and saves; the panel stays. Cancel #4
  closes it. Frame Rate's rows are 30 / 60 / 120 / Unlocked (FUN_1405064f0: 30, 60, 120, none). COkButton's rows are
  the face buttons' glyphs per icon type (E3F2/E3F3, E412/E413, E432/E433); choice 1 makes Circle decide
  (FUN_1404ebe90 / FUN_1404ebe20 swap the decide and cancel masks).
- **CScreenMode** applies a new mode at once, then CResolutionConfirmMenu (FUN_1405274a0 / FUN_140527cd0) on
  `win_count.l2d`: "Apply new resolution settings?" (0x35810b), Yes / No side by side with No first, the seconds
  (`(frames + 59) / 60`), se #3 as it opens, 16 frames before input, 15 x 60 frames to answer, no cancel, the time
  running out answers No, anim 2 and 30 frames to close. Yes saves; No puts the old mode back.
- **The slider edits.** CSoundMenu (FUN_14050b240): decide on a volume: rows 5 / 3, light hidden, help 0x338105;
  left / right step 1..=10 (FUN_14050b0b0; #1 only when it moved) heard at once; decide keeps and saves, cancel puts
  it back; Insert in the edit sets 10 and saves at once; Insert on the list asks 0x35810a when any volume is off 10.
  CKeyboardMenu (FUN_14050ee50): Mouse Sensitivity (+0x24) 0..=40, default 20, shown "%.1F" of `(v + 10) / 10`
  (disassembly of FUN_14050ea40) on the slider at `v * 6.2`; it takes effect on decide; Insert asks 0x358106 and Yes
  sets 20 and saves, the edit stays.
- **The list handler** FUN_140507100 wraps at both ends; FUN_140507560's fifth argument makes it horizontal. The
  first run's question is made horizontal (left / right; up / down do nothing). In CInitialSettingMenu the light is
  attached to the page's group (node 20 / 30, FUN_140511d90) and the finger to the chosen node, so both ride the
  root's anim 5 out; at the page change the light is re-attached and glides from where it stood (FUN_140505c30
  without the snap) to No (or back to the row).

## What changed

- `main::game_settings::choices` (new): the four panels, the countdown question, the volume and sensitivity slider
  edits, the wrapping list step, their help and unit tests.
- `main::game_settings`: Display gains Frame Rate (rows Screen Mode, Frame Rate, Refresh Rate, Brightness,
  Colorblind), Gamepad gains Confirm; decide opens the panels / sliders; lists wrap; Insert on Sound asks; the yes /
  no questions use the menus' words (set 53) and Yes / No labels; the pad's decide / cancel follow Confirm. Left /
  right change only Button Icons on its row now.
- `main::game_settings::lists`: Frame Rate's value, Confirm's layout-800 row with its glyph, Mouse Sensitivity on the
  exe's scale, the rows' looks and the description while a panel or slider is up, icon glyphs in the description.
- `main::game_settings::first_run`: rows wrap, the question moves with left / right only, the cursors stay up and
  ride the page change.
- `main::game_settings::title_host`: an unattended run does not change its window mode.
- `main::launcher::collection_menu`: `Sheet::Count` reads `win_count.l2d` with the extras.
- `visual::settings::SavedKeys`: Confirm and Mouse Sensitivity kept with the key table; `visual::input`: the config
  copy's write puts them at +0x32 / +0x38.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS with `--no-fail-fast` (`test-out2.txt`); the first run hit the known `frame_limit` wall-clock flake, which passed alone |
| New unit tests: panels' stored values and stores, Frame Rate off its rows, Confirm glyphs and help, wrapping, slider ranges and the sensitivity's text and frame, the countdown's waits and timeout, rows to panels / sliders, Display / Gamepad / Keyboard row values, the config copy's Confirm and sensitivity | PASS |
| `a1`: title run with scripted presses | FAIL, fixed: the countdown never advanced (its wait ran on a copy) |
| `a2`: first run (rows wrap down / up, decide, up ignored, right / left / left to Yes); Esc, main list wraps to Quit Game; Screen Mode → Borderless, countdown, Yes; Frame Rate → up, up (wraps) → Unlocked; Refresh Rate → On; master volume 8; BGM changed and cancelled; Insert → Restore all → Yes; Confirm → Circle; Mouse Sensitivity +3, Insert → Yes (20), +1 | PASS: log lines for each, settings file display 1, frame cap 0, V-Sync on, volumes 10, Confirm on, sensitivity 21; the config copy changed only at +0x32 (1), +0x34 (layout), +0x38 (21) and two movement keys; 28 captures (`sheet-a2-*.png`) |
| `a3`: Confirm back to Cross after the help-glyph fix | PASS (`sheet-a3.png`) |
| Room overlay run | NOT RUN (the same code paths as the title; T630's room run stands) |
| Real key presses, mouse, pad by hand; a real screen-mode switch | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty and what is not built

- Display Resolution is not offered: the rewrite keeps no resolution setting (its window takes any size; fullscreen
  keeps the desktop's mode) [rewrite]. Voices is not offered: the rewrite's mixer has no voice bus [rewrite].
- Frame Rate shows a cap the camp's Graphics page set that is none of the four rows as its number, with no check;
  while V-Sync is on the rewrite paces by the monitor and ignores the cap, as before [rewrite]. Whether the exe
  applies both at once was not traced.
- The Confirm swap moves the overlay's pad decide / cancel and (as before T647) the keyboard's Confirm / Cancel
  slots; whether the exe also swaps the pad's buttons in the field was not traced.
- The overlay's yes / no window still takes up / down as well as left / right [rewrite]; its own list handler
  arguments were not traced. Held-key repeat on left / right is not built.
- The light cursor glides in screen space; the exe's is attached to a node and glides in that node's space
  [inference, visually close].

## Verdict

PASS for the change: the Display page has Frame Rate, the Gamepad page Confirm; Screen Mode, Frame Rate, Refresh
Rate and Confirm open their panels, Screen Mode with the countdown question; the volumes and Mouse Sensitivity edit
on their sliders on the exe's scales; lists wrap; the first run's Yes / No move with left / right and the cursors
ride the page change; unattended title runs show and save each. No hand play and no side-by-side with the game.

## Next

A player's check with real keys and a pad; Button Calibration and CButtonIcon's page; Display Resolution and Voices
if the rewrite gains a resolution setting and a voice bus.

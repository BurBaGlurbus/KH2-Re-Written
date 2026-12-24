# T630 — Game Settings: open from the title, the first run's keyboard layout question, the lists on the game's layouts, Before You Stream...

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for GitHub issue #188 (requested by burba). Gate: PC settings;
no final gate is inferred. Prerequisites: T521 (the overlay), T599 (what opens it), T611 (the pages' own layouts).
Build identity: detached worktree from local `main` `9a6d0890` plus this change, package 0.1.2, Rust 1.99.0
Windows MSVC. Source: the selected Steam KH2FM build (Steam build 15194255) and the collection's
`Image/SettingMenu` package, validated each run; the install and the player's own `config1525.dat` were only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t630\`
(`t630-title-first-run-lists-spec.md`; Ghidra outputs `out\b1`..`b4`, `s1`..`s3`, `d1`..`d7`, `f1.txt`; layout dump
`out\l2d-dump.txt` from a temporary ignored test that was removed; package probes `names630.py`, `icons.py`), plain
headless Ghidra 12.1.4 on the read-only project copy `ghidra-kh2-t599`, no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t630\` (`f1`, `t1` title runs, `r1` room run: logs, captures,
settings files, contact sheets `sheet-f1.png`, `sheet-t1-0..3.png`, `sheet-r1.png`; `run-title.ps1`,
`run-room.ps1`; `checks.txt`).

## What the executable does

- **The title allows the overlay** while its rows take input: FUN_1402b35a0 sets the allow flag every frame once
  the cursor layout exists and clears it when the title decides, idles into the demo or leaves. The overlay then
  runs in place of the game's frame.
- **The first run.** The widget's first-run flag is set at boot and raises the open request on the first frame;
  CSettingMenu clears it when config1525.dat reads, otherwise makes CInitialSettingMenu (FUN_1405111d0 /
  FUN_1405122e0) before applying everything and closing. That menu is `initialsetting.l2d` layout 1: the title
  band, the panel and its help, three layout rows (cursor anim 4, decided anim 7), the keyboard picture held at
  {1, 0, 2}[row], a light cursor (sequence 111) on the row's light point and a finger (sequence 104). Decide → 7
  frames → the root's anim 5 → the question page (anim 6): "Begin with these settings?" with Yes / No, No first.
  Yes stores the layout, closes the layout (anim 2), shows layout 2's "Creating system data..." while saving (60
  frames), moves the keys to the layout's defaults unless custom, closes (20 frames). No goes back to the rows. No
  cancel on either page. The key help swaps its keyboard icons for the overlay's (D-pad, Confirm, Cancel glyphs).
- **The lists.** The main list (six layout-700 rows on layout 150, the chosen one anim 4, or 5 with the others 3
  while a page has the input) stays on the left; the page of the main cursor's row is shown beside it at all
  times, dimmed (rows anim 3) until opened; layout 100's picture is held at the main row; the description
  (node 182) shows the row's help. Display, Sound, Gamepad and Keyboard are layout 200 with one row each at nodes
  211..215: layout 750 (label above, value box) or 950 (label, number and slider held at `(v - 1) * 27.555555`);
  Gamepad adds layout 400 (the pad picture), Keyboard layout 350 (the keyboard picture held at the layout).
- **Before You Stream... (CCautionMenu)** is layout 450: its title, the streaming terms and the site's address
  row (anim 3, 4 when opened, 5 as decide opens the site with ShellExecuteA, 24 frames). Cancel returns.
- **The text** of all of these is `<lang>/ctd/ct00100.ctd` in `Image/SettingMenu` (the entry the launcher research
  called #99): sets 50..53, message ids `set << 16 | id`.

## What changed

- `data::ctd` (new): the CTD reader, keyed by message id. `launcher::collection_menu` reads `ct00100.ctd` with the
  extras (`Art::message`), and `light_cursor_of` draws another file's light cursor.
- `main::game_settings`: a `Host` trait (tick, unattended, game folder, log) so the overlay runs over any part; the
  room's system and the new title host share `run` / `frame`; `Page::Caution`; Before You Stream... opens its page
  and, on decide, the site (an unattended run only logs it); the lists are drawn by `lists`.
- `main::game_settings::title_host` (new): the title part gets the settings file (beside the title config, as the
  room keeps it; `KH2RW_SETTINGS_FILE` for measuring runs), the PC bindings and a host resource; Esc / Square open
  the overlay where the title allows it; the window follows Screen Mode / V-Sync; Quit Game quits.
- `main::game_settings::first_run` (new): CInitialSettingMenu on `initialsetting.l2d`, saving to the rewrite's
  settings file. It runs when that file is missing or does not read (`SettingsRes::first_run`, `save_now`).
- `main::game_settings::lists` (new): the main list on layout 700 with the page beside it, Display / Sound /
  Gamepad / Keyboard on layouts 200 / 750 / 950 / 400 / 350, Before You Stream... on 450, all in the menus' words.
- `main::title`: the overlay's systems; the title's frame waits while the overlay is up; the allow flag; Esc quits
  only where it does not open the overlay; the settings' volumes on the title's mixer; `--autoplay-settings` (no
  title presses, captures at `KH2RW_TITLE_CAPTURES`).
- `test_room::settings_room`: `window_look` (shared with the title), `save_now`, `first_run`.
  `visual::settings::Settings::reads`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS (`checks.txt`) |
| New unit tests: CTD entries by set and id, refused files; first-run waits and looks, the key help's icon swap; pages per main row, slider frames, Display values | PASS |
| `f1`: title with no settings file, rows → AZERTY, decide, question, Yes | PASS after a fix (the help icons overlapped their words: the align byte is horizontal × 3 + vertical); log `first_run_saved` layout 1 at tick 227, `first_run_closed` at 307; captures of the rows, the question, the close and the message |
| `t1`: the same first run, then the title (menu at tick 973), Esc at 1150: each main row's page, Before You Stream... opened and decided (log: the address, not opened in an unattended run), Display opened, V-Sync on, brightness 2 on its page, committed; Sound opened, master 9, cancelled; Keyboard opened; Esc closes | PASS: the settings file holds AZERTY, its keys, V-Sync on, brightness 2; 19 captures (`sheet-t1-*.png`) |
| `r1`: the room's overlay (camp top page), Sound page, back, Esc | PASS: the same lists in the room, the camp after closing |
| Real key presses, mouse, pad, the real browser opening | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty and what is not built

- The rewrite's rows are fewer than the exe's (no Display Resolution, Frame Rate, Voices, Confirm); they take the
  first anchors [rewrite]. Screen Mode, Refresh Rate and the volumes change with left / right on the row; the exe
  opens CScreenMode / CVSyncMode and an edit state with its own help and Insert [rewrite]. Mouse Sensitivity's
  slider shows the rewrite's 1..10 on the volume slider's steps; the exe's "%.1F" scale is not traced.
- The first-run question's left / right / up / down all move between Yes and No [inference]. Where the light and
  finger stand while the root changes pages is not traced; they are hidden then [inference].
- The rewrite's first run is "no readable settings file", so a player who already has `kh2fm-settings.json` will
  not see it. It is asked on the title (the first game part), not over the launcher.
- Still the rewrite's: the hint line at the bottom, the yes/no window's words, Button Calibration (refused).

## Verdict

PASS for the change: the overlay opens on the title, the first run asks the keyboard layout on the game's own
menu and saves it, the lists and Before You Stream... are drawn on the game's layouts with the game's text, and
unattended runs on the title and in the room show and save them. No hand play and no side-by-side with the game.

## Next

A player's check with real keys on the title; the Display / Sound pages' own edit states (CScreenMode, CVSyncMode,
the volume edit) and the missing rows if the rewrite gains them; Button Calibration.

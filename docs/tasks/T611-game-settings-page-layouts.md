# T611 — Game Settings: brightness, colour filter, keyboard layout and key table on their own layouts; the warning band

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for GitHub issue #188 (requested by burba). Gate: PC settings;
no final gate is inferred. Prerequisites: T521 (the overlay), T599 (what opens it, key capture), T570 (key caps).
Build identity: detached worktree from local `main` `b50a00fb` plus this change, package 0.1.2, Rust 1.99.0
Windows MSVC. Source: the selected Steam KH2FM build (Steam build 15194255) and the collection's
`Image/SettingMenu` package, validated each run; the install and the player's own `config1525.dat` were only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t611\`
(`t611-pages-spec.md`; Ghidra outputs `out\a1`..`a8`, `s1`..`s3`, `v1.txt`, `dd1`..`dd3`, `r1`, `r2`, `fo1`,
`fs1`; L2D dumps `out\l2d-dump*.txt` from temporary test code that was removed), plain headless Ghidra 12.1.4 on
the read-only project copy `ghidra-kh2-t599`, no MCP. Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t611\`
(`p1`, `p2`, `p3`, `dbg1`: logs, captures, settings files, contact sheets `sheet-p3-*.png`; `checks.txt`).

## What the executable does

- **Each page is a layout of `setting_1525.l2d` driven by its class.** The SettingMenu layout calls set a node's
  text, its anim, or hold it at a frame (CD2SeqCtrl speed = frame): that is how the sliders, the key pictures and
  the key cells pick their look.
- **Display Brightness (CBrightness).** The Display page hides its rows, the menu frame (layout 150) and its own
  layout; after 15 frames layout 550 appears: its picture (node 551, pack 2), the window (552, 20-frame appear),
  the help and key help (561: "Set display brightness.", the decide key, "OK", the cancel key, "Cancel") and the
  slider (562 held at `(value + 50) * 2.4554455`, the number beside it). Left / right step 1 in -50..50, sound
  #1 only when the value moved, previewed at once; decide commits and saves, cancel puts the value back; the window
  disappears (20 frames) and the Display page comes back and waits 15 frames.
- **Colorblind (CColorBlindness).** Layout 1020: picture (1021, pack 3), window, help, the Filters row (1024) with
  the type's name, the Strength row (1025), its slider (1026 held at `(strength - 1) * 27.555555`, greyed with the
  filter off), arrows where the type can still move. The chosen row's look follows FUN_14051ac20. 15 frames
  before it appears, 7 after; 15 to close.
- **Keyboard Layout (CKeyboardType).** Layout 250 beside the Keyboard list, three layout-850 rows at its nodes
  261..263, a check on the stored layout, a light cursor of its own at the row + (265, -5). A new layout is set
  and saved at once (or after the 0x358105 question when the keys are custom); the panel stays until cancel.
- **Key Configuration (CKeyConfig).** Layout 300 replaces the list: the title, Main / Sub heads, ten layout-1000
  rows at nodes 311..320 (action, Main and Sub key caps from the icon font, lock marks), each row's and cell's
  frame from its bits and the chosen column, other rows dimmed while a cell waits, the keyboard and mouse pictures
  held at the chosen row's key caps, the scroll knob (sequence 113) and the help (0x348302, 0x348307 on a locked
  row, 0x348306 while a cell waits).
- **The warning band.** Layout 500 with "Key configurations have been changed." (0x348305) appears (anim 1, 15
  frames) when a cell loses its key to another and goes (anim 2) when none has.
- **Key help icons.** E3D0 / E3D1 are the key-name table's first two entries: in keyboard mode the Main keys of
  Confirm and Cancel.
- **First run (traced, not built).** At boot the widget's first-run flag is set and opens the overlay; reading a
  valid `config1525.dat` clears it, otherwise the settings are the defaults and CInitialSettingMenu asks the
  keyboard layout before the overlay closes again.
- **Before You Stream... (traced, not built).** Layout 450 with the title, a body text and the site's address;
  decide opens the address in the browser (ShellExecuteA "open"), cancel closes.

## What changed

- `main::game_settings::pages` (new): the four pages and the warning band, their waits in game frames, the
  exe's step rules (`brightness_step`, `filter_step`), row and picture frames (`row_frames`, `picture_frames`),
  the key list's scroll, and a `game_settings_page` log event.
- `main::game_settings`: Display Brightness and Colorblind open their pages (the Filter Strength row is gone:
  strength is on the Colorblind page), Keyboard Layout opens its panel, Key Configuration draws on layout 300;
  the list's cursor hides while a page has its own; a page's saved values stay when the list is cancelled.
- `main::launcher::collection_menu`: `extras` reads packs 2 and 3 and the icon font (`FontIcon.inf`,
  `Icon.tm2`) for the in-game overlay only; `node_at` / `sequence_at` hold a node at a frame; `Art::icon`.
- `data::l2d`: the key table runs to the last key a layer uses. The count in the SQ2@ header is shorter than the
  table in `setting_1525.l2d` (947 of 1833 in pack 1), so every key past it was dropped: the sliders, the key
  pictures' highlights and the light cursor's pulse did not move. This also affects the launcher's screens.
- `test_room::camp_tick`: while the overlay is up the camp's settings copy follows the overlay's instead of
  overwriting it every frame (brightness and filter changes were reverted the next frame).
- `visual::key_config::KeyConfig::row_bits`; `visual::sprite_player::key_id` made public.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS (`checks.txt`) |
| New unit tests: brightness and filter steps and their sounds, slider frame spans, page waits, row / cell frames, key pictures, key list scroll, warning band anims, icon font entries, keys past the header's count, row bits | PASS |
| `p1`, `dbg1` (first build) | FAIL, fixed: values reverted each frame by the camp's copy; waits counted render frames; keys past the count missing |
| `p3`: camp, Esc; Display → Brightness, right x3, decide; Colorblind, Type 1, strength 3, decide; back; Keyboard → Keyboard Layout, AZERTY, back; Key Configuration, Block's Main ← Space, back | PASS: `game_settings_page` events show brightness 3, Protanopia 3, AZERTY; the settings file holds them and the AZERTY default keys; captures `p3\test-room-00`..`16` (sheets `sheet-p3-0..2.png`): list going, brightness window appearing / at 0 / at 3 / closing, colour page off and Protanopia 3, layout panel and its check, key table, a waiting cell, the warning band and the red unassigned row, the leave question |
| Real key presses, mouse, pad on these pages | NOT RUN |
| Side by side with the installed game's overlay | NOT RUN |
| The launcher's screens after the key-table fix | NOT RUN (unit tests only) |

## Uncertainty and what is not built

- The key help shows the keyboard's caps; the pad's icons (FUN_1404e7bb0 / FUN_1404e8000) are not used here
  [rewrite]. The button guide (CButttonGuide), the full-screen layer (layout 600) and the held-key repeat of left
  / right (FUN_1404efd10) are not built; the bottom hint line stays [rewrite].
- The Display, Sound and Gamepad lists are still the rewrite's row list on layout 150 (the exe's Display page is
  layout 200 with layout-750 rows) [rewrite].
- The yes/no window's text is set by the rewrite; the strings are English from the settings menu's text, not
  read from its CTD [rewrite].
- Not built: opening the overlay from the rewrite's title (the title is its own part without the room's settings
  and controls), the first run's open with CInitialSettingMenu, Before You Stream... (its text CTD entry is not
  resolved), Button Calibration (gilrs has no raw DirectInput index).

## Verdict

PASS for the change: the four pages draw on their own layouts with the exe's looks and rules, the warning band
shows, and an unattended run sets brightness, filter and layout and saves them. FAIL found and fixed on the way:
the L2D key table was cut short. No hand play and no side-by-side with the game.

## Next

Open the overlay from the title; the first run's keyboard-layout question; Before You Stream... with its text read
from the package; a player's check with real keys.

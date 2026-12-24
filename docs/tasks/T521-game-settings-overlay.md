# T521 — Game Settings overlay: brightness, colour-vision filter, button icons, key configuration

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-09, requested by burba in the project thread (GitHub issue #188). Gate: PC settings; no final gate is inferred.
Prerequisites: T256 (PC controls, config1525.dat), T435 (the collection's SettingMenu art in the launcher). Build identity: local `main` from `1b0a5ffc` plus this change, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read.

The issue left a choice open: the options as rows of the rewrite's own Settings page, or the PC version's overlay on Esc. burba had not answered; the coordinator asked for the overlay, built so its options could also become Settings rows. The values live in `visual::settings::Settings`, so either front end can show them.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\menus-sound-20261108\settings-overlay-spec.md` (headless Ghidra 12.1.4 on read-only project copies; the exe's DXBC disassembly in `playable-room-20261008\shader-01\`). Run outputs: `%USERPROFILE%\kh2-menus-sound-out\gs1`, `gs3`, `f-plain`, `f-filt`.

## What the executable does

- The final full-screen copy (pixel shader 046, `cbConstantPS` at cb6) raises the picture to `inverseGamma = 2.2 / (b + 2.2)`, b = Display Brightness / 50 (-50..50, `FUN_1401268c0`), then, for a colour-vision type 1..3 (protan, deutan, tritan), takes one of 11 tabulated simulation matrices per type by strength 1..10 and adds the error-shift matrix times what the simulation loses (`FUN_140125d00`, clamped by `FUN_140506240`). It works on the gamma-encoded picture and does not clamp.
- CSettingMenu (`FUN_1404f94b0`) lists Display, Sound, Gamepad, Keyboard, Before You Stream..., Quit Game (table 0x140782a38); Esc or cancel on the list closes it; se7777 #1 cursor, #2 decide, #3 open, #4 cancel, #5 refusal. Pages preview a value as it changes, commit and save on decide, revert on cancel.
- Button Icons (CButtonIcon): Auto, or Type 1..3, which replace the pad family in the prompts (`FUN_1403af840`).
- Key Configuration (CKeyConfig): action table 4 (25 rows → config slots and camera codes), Main and Sub keys; assigning a key takes it from every other cell (`FUN_140521ab0`); camera rows and the D-pad up/down Sub cells are locked; keys without a key-cap glyph are refused (`FUN_140521440`); Delete clears, Insert restores the defaults; leaving checks for unassigned Main keys. Keyboard Layout resets the keys to the defaults with WASD or ZQSD (`FUN_1405064b0`).

## What was built

- `visual::screen_filter`: the copy as a Core2d post-process on the camera that composes the frame (scene, HUD, menus), with the exe's matrices; skipped when it would change nothing.
- `visual::key_config`: the table, steal rule, locks, refused keys, leave questions, layouts.
- `visual::settings`: Display Brightness, Colorblind type and strength, Button Icons, Keyboard Layout, saved keys.
- `main::game_settings`: Esc over the field opens the overlay on `setting_1525.l2d` (layouts 100 and 150, row sequence 210, light cursor 101) with the six rows; Display (window mode, V-Sync, brightness, colour filter, strength), Sound (the rewrite's three volumes), Gamepad (Button Icons), Keyboard (layout, Key Configuration, camera speed), Quit Game (asks, then leaves). The field stands still while it is up. `KH2RW_GAME_SETTINGS=<tick>:<press>,…` scripts unattended presses.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| Unit tests (new: brightness exponent, matrix pick and clamp, the shift on red and grey, key steal/locks/leave/capture, layouts, page ranges) | PASS |
| tt06 with a settings file setting protanopia at strength 10 against the same tick without (`f-plain`, `f-filt`) | PASS: a wall patch goes from (153, 89, 65) to (175, 112, 88); the CPU formula gives (174, 112, 88). |
| Scripted overlay run in tt06 (`gs1`) | PASS: opens over the frozen field; Display page shows Protanopia / 5 after the presses; Keyboard page; closes. |
| Key capture with real key presses, pad presses, the saved file, Quit Game's exit | NOT RUN |
| Against the installed game's overlay | NOT RUN |

## Uncertainty and what is not built

- Each option has its own layout in the exe (550 brightness slider, 1020 colour filter, 250/850 layouts, 300 key table); here every page is the row list with the value beside it.
- Button Calibration and Before You Stream... are listed and refused; screen resolution, frame rate and the voice volume are the rewrite's own rows or absent.
- Values are saved in the rewrite's settings file, not in the collection's `config1525.dat`.
- The keyboard prompts (code 0x09) still show the default key caps after rebinding.
- What opens the overlay in KH2 (Esc on the field or a Steam hook) and whether the field pauses were not traced; Esc and a paused field are the rewrite's reading. Esc no longer quits the room: Quit Game does.
- Type 1/2/3 are Xbox, PlayStation and generic glyph columns (the icon sheet's content), not traced device names.

## Verdict

PARTIAL: the colour filter and brightness match the exe's math; the overlay runs with its pages; per-option layouts, calibration, real key capture and the comparison with the game remain.

## Next

Show rebound keys in the 0x09 prompts; draw the brightness and colour pages on their own layouts; let burba choose whether these rows also go on the Settings page.

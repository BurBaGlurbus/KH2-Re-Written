# T520 — Tutorial windows: button icons, the held play clock, Start's bare pause, the cutscene windows

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (GitHub issue #184). Gate: field tutorials; no final gate is inferred.
Prerequisites: T471 (field tutorials), T140 (the pause-definition list), T500 (event opcodes). Build identity: local `main` from `1b0a5ffc` plus this change, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\field-tutorial-20261107\field-tutorial-spec.md` (§3 input and Start, §5 what is paused, §6 the cutscene windows), `%LOCALAPPDATA%\KH2FinalRewrite\research\playable-room-20261008\text-codes-01\text-codes-spec.md` (§1 the icon quad), new decompiles of `FUN_14031d3c0`, `FUN_1402e4c20`, `FUN_1403ad540`, `FUN_1403ad610`, `FUN_14031d860`, `FUN_14031eed0` in `%LOCALAPPDATA%\KH2FinalRewrite\research\menus-sound-20261108\me\out\` (headless Ghidra 12.1.4, read-only project copy). Run outputs: `%USERPROFILE%\kh2-menus-sound-out\tt06p\`, `tt06p.jsonl`.

## What the executable does

- Code `09 b` in message text (`FUN_1403b0280` case 9): `FUN_1403af9e0` turns the prompt bytes 0xda..0xf9 into the bound key's caps (keyboard used last) or the pad family's button (`FUN_1403af840`); `FUN_140406ed0` draws the cell from the font image's `icon` plane as a square of trunc(28k) − 4 px, 2 px right of the pen, its bottom at the line baseline + 4k − 1, untinted at the text's alpha; the pen moves by the icon's width (`FUN_1403e2130`), and the icon costs the typewriter a glyph.
- WINDOW_SYSTEM_TUTORIAL's constructor sets `DAT_140abb854` bit 3: `FUN_1401570f0` counts play time only while that word is 0. It also pushes pause definition 0xc (`FUN_1403ad610(0xc)`); the field's Start handler (`FUN_1401572b0`) then opens that mode-8 list (`FUN_1402e4c20`) instead of the camp. Row 0xc has no items, backdrop group 0 and no exclusive flag, so Start or Cancel closes it. The list's opening (`FUN_14031d3c0`) reads only the backdrop (+0x14); the row's +0x16 is not read on this path.
- Cutscene opcode 0x2d (`FUN_1402d0100`) kind 1 makes a YS::WINDOW_TUTORIAL (`FUN_1403bb790`): the type-4 box, 432 wide, top at 52, `ftst` colour 6, the picture code; it waits in state 3 until mode 1 closes it (slot 7) or mode 2 sees state 3.

## What was built

- `visual::dialogue`: the 0x09 icons in the text engine (measure, draw, cost) and `TalkWindow::set_pad` / `draw_with_icons`.
- `test_room::field_tutorial`: loads the `icon` plane, resolves the prompts with the device used last (the camp's glyph set), and holds the play clock while the window exists (`SaveState::clock_held`).
- `test_room::tutorial_pause`: Start while a system tutorial is up opens pause definition 0xc over the field; the field stands still until Start or Cancel. `KH2RW_TUTORIAL_PAUSE=<open>,<close>` presses Start in unattended runs.
- `cutscene::stage`: kind-1 records open `TalkWindow::tutorial(.., false)` with the world's `ftst` 6 and the icon plane; kind 0 stays the balloon.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` (new: icon measure/draw/cost, held play time) | PASS for the new tests; see the merge note on the timing test |
| 420-tick `--autoplay` in tt06 with the release build, `KH2RW_TUTORIAL_PAUSE=60,150` (`tt06p`) | PASS: `tutorial-campme` opened 0x44b3 at tick 2; the text reads "…opened with [M]" with the keyboard cap drawn; Start at 60 opened the bare pause (screen darkened by backdrop group 0, camp not opened), the 3D scene at ticks 100 and 140 is pixel-identical (only the debug overlay line differs), Start at 150 closed it and the field resumed. |
| Event tt04 `110a` (kind-1 record at frame 31), `--autoplay` captures at frames 36..62 (`ev1`) | PASS: the type-4 box at the top, "Your morale has increased. (Strength +1)" with its advance arrow; the wait at 59 released after the autoplay read. |
| Against the installed game | NOT RUN |

## Uncertainty

- The pad family comes from the camp's last-device tracking; with no camp resource it defaults to an Xbox pad.
- Keyboard prompts use the exe's default bindings; rebound keys (issue #188) are not reflected yet.
- The mission countdown (`FUN_1401571b0`) also stops on bit 3; the rewrite's countdowns are per minigame and were not wired to it.
- Row 0xc's +0x16 (15) is not drawn; no reader of it was found on the open path.

## Verdict

PASS for the build, unit checks, the tt06 run and the tt04 cutscene window; the comparison with the game is NOT RUN.

## Next

Reflect key rebinding (#188) in the keyboard prompts.

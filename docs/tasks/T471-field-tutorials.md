# T471 — Tutorial windows during play

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (GitHub issue #184). Gate: field tutorials; no final gate is inferred.
Prerequisites: the talk window (`visual::dialogue`), the object script engine (`test_room::enemy_script`, mission scripts). Build identity: local `main` from `5165968` plus this change, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\field-tutorial-20261107\field-tutorial-spec.md` (headless Ghidra 12.1.4, read-only project copies), the scans of every ARD world script and object model for the tutorial natives (`scan\`).

## What the executable does

- The field tutorial is not the camp notice. Native 1:296 (`trap_tutorial_open`, `FUN_1404316e0`) takes a **message id** and makes a `YS::WINDOW_SYSTEM_TUTORIAL` (`FUN_1403bb600`): a message window of type 4 (box groups 79/80/81), no tail, its top edge at y 52, the box 432 wide (`FUN_1403bc530`), `ftst` colour 6, the picture code `0x0f a x y` drawing group a + 1 at (x, y). It pages on decide or cancel with se000 #24 and closes itself after the last page.
- While it exists, native 1:301 reports true (`DAT_142a16328`); scripts that poll it wait. The field keeps running; the play clock stops and Start opens the bare pause definition 0xc.
- The callers are small ARD world scripts named `tutorial-*` (tt06, tt14, tt28, tt32, hb10, hb13, bb03, mu00, mu07, eh18): each checks a save flag (0:59), opens the tutorial and sets the flag (0:57). The flags are the save's words at 0x2400, so a seen tutorial is skipped by the script, not the native.

## What was built

- `TalkWindow::tutorial` (`visual::dialogue`): the type-4 box, fixed width, position, the self-closing variant and the picture code.
- `test_room::field_tutorial`: on entering an area, every `tutorial-*` world script of its ARD runs as a script object (trigger 3); the save flags are read from and written back to the save image at 0x2400 (so they are saved with the game); a 1:296 opens the window with the world's message; 1:301 is answered for every script (`HostFacts::tutorial_open`); decide or cancel pages on.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (clean export of `HEAD` plus this change) | PASS |
| `cargo test --locked -p audio -p data -p visual -p main` (new: picture code, `tutorial-*` entry pick) | PASS |
| A 460-tick `--autoplay` in tt06 with the release build (`%LOCALAPPDATA%\KH2FinalRewrite\research\field-hud-20261107\runs\tt06a`) | PASS: `tutorial-campme` ran, message 0x44b3 opened at tick 2, paged with se000 #24 and closed itself at tick 376; its picture code drew the Kingdom Key pointing at the navigation map. The text's button icon (code 0x09) is missing: the talk text engine does not draw icons yet. |
| Against the installed game | NOT RUN |

## Uncertainty

- How the area starts its world scripts was not traced; the rewrite starts only the `tutorial-*` ones, once per entry.
- The text uses the event font as the world map's tutorial window does; the trace infers the system font (font 0) for these windows.
- The play clock's stop and the Start → pause 0xc mapping are not built.
- Cutscene opcode 0x2d's tutorial windows (stat-up and munny notices) are not built.
- The save keeps 8 flag words from 0x2400 [I: the array's length is unknown; the shipped flags are 33..43].

## Verdict

PASS for the build, unit checks and the tt06 run; the other areas' tutorials and the comparison with the game are NOT RUN.

## Next

The button icons (code 0x09) in the talk text, then the cutscene windows of opcode 0x2d.

# T1181 — The game-over list sits under Sora, as in the installed game

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("the death screen should look like
this please fix it", with a 1920x1080 capture of the installed game's game-over screen). Gate: development of the test
room only; no gate moves. Prerequisites: T140 (the game over). Build identity: local `main` at `c1fc2a60` plus this
change, Rust 1.99.0 Windows MSVC, a release build (other threads' uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout):
- burba's capture of the installed game, `.local/game-over-reference.png` (ignored, not committed);
- the T140 decompiles `%LOCALAPPDATA%/KH2FinalRewrite/research/game-over-20261016/out/d13`, `d15`, `d10`, `d27`;
- `obj/GAMEOVER.mset` collection 0xfc listed in `%LOCALAPPDATA%/KH2FinalRewrite/research/game-over-20261204/files`;
- the tours (before, a long-hold one, after) under the session scratch folder; the after capture is
  `.local/game-over-after.png` (ignored).

## What was wrong

Our list stacked Continue and Load Game about the `pause.2ld` group 10 prop (256, 216), boxes centred at 44% and 52%
of the screen height, on top of Sora. In burba's capture they are centred at 68% and 76% (y 739 and 822 of 1080), under
him: about y 316 in layout units, 100 lower.

## Findings

- `pause.2ld` has one layout, one scene and one prop (group 10, translate (256, 216)); the row groups' pitch is 32. The
  stacker FUN_14031db80 sums the UiPadding (group record +0x20, FUN_140192e00) of the three header items FUN_14031f1f0
  makes (the panel, the title group 0xe, the model item group 0xd) and the rows; groups 13 and 14 have a UiPadding of 0,
  so the code read gives 216. Where the installed game adds the other 100 units was not found [U].
- Sora's model was already in place and the right size (box x 738–1256 against the capture's 748–1258). His pose is
  the set's only `0010` motion (entry 2 of `AK10`, 150 frames at 30 fps, looping): he turns slowly as he floats, so a
  still shows one moment of it. A tour that held the list for 330 ticks shows the capture's side-on pose around tick
  146; the old tours only captured the first ticks and the buttons covered him.

## Change

- `visual::pause_definition`: a list with a 3D model (the game over's) stacks its rows `MODEL_LIST_DROP` = 100 layout
  units below the anchor. Lists without a model (the cutscene pause, Mickey's prompt, the mission and tutorial
  lists) are unchanged. The glove and the light follow the rows as before. Continue and Load Game behave as before.

## Checks

- `rustfmt --check` on the changed file, `cargo clippy -p visual --all-targets --locked -- -D warnings`: PASS.
- `cargo build --locked --release -p main`: PASS.
- `--game-over-tour` at 1920x1080 (`KH2RW_SETTINGS_FILE` with Window, 1920x1080): list at real tick 334, Continue at
  485, reload. Measured against the capture: Continue's red box y 704–770 (capture 704–773), x 751–1221 (751–1223);
  Load Game's blue box y 787–853 (786–857); Sora's box y 356–512 (375–522, he floats). PASS by sight.
- No unit test covers the list's place (the suite was cut to two tests in T706); none added, none run.

## Uncertain

- The 100 units come from the capture, not from the exe; the cutscene pause list was not compared with the installed
  game and keeps 216.

## Verdict

PASS by sight against burba's capture. Next: find the exe's source of the drop if the cutscene pause turns out to need
one too.

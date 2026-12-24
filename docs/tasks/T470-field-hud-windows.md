# T470 — Field HUD: EXP popup, NEXT EXP, munny window, information bar, navigation map

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (GitHub issue #183). Gate: field HUD; no final gate is inferred.
Prerequisites: T420 (GPU HUD canvas), the level-up panels and treasure windows (`visual::level_up`, `visual::treasure_info`), `visual::hud_slots`. Build identity: local `main` from `5165968` plus this change, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read.

Private evidence (outside the checkout): the trace `%LOCALAPPDATA%\KH2FinalRewrite\research\field-hud-20261107\field-hud-spec.md` (headless Ghidra 12.1.4 on a read-only project copy; decompiled routines in `out\`), the run captures under `runs\` there.

## What the executable does, and what was built

All five windows are made by `FUN_14017b1d0` from the HUD start-up; their slot heights stack through the table `visual::hud_slots` already keeps, and every stacking window eases to its stack with `FUN_140182c60` (40 % of the gap a tick; `hud_slots::ease`).

- **EXP popup** (`dk::Exp`, `visual::exp_popup`): a kill that grants EXP while Sora is below level 99 (`FUN_14017ca70` from `FUN_140410af0`) shows the EXP on the `fiel` sheet (root group 0x10, digits 6..15, centred), projected from the enemy's TARGET point every tick, 71 ticks, no sound.
- **NEXT EXP** (`dk::NEXT_EXP`, slot 14, `visual::field_counter`): opened by every popup with the EXP Sora still needs (`FUN_1403a14b0`); a new value restarts it; 131 ticks.
- **Munny** (`dk::GET_MUNNY`, slot 17): each munny prize picked up adds to the number and restarts the window (`FUN_1403dca50` → `FUN_14018e520`).
- **Information bar** (`dk::INFORMATION_WINDOW`, slot 1, `visual::info_bar`): the mission objective as a mission starts (`FUN_1403a3fd0`, the mission record's +6 message); se000 #34, a 180-tick hold, then the text scrolls left 0.5 a tick through a 190-unit scissor and the bar closes.
- **Navigation map** (`dk::Radar`, `visual::radar`, `test_room::nav_map`): the area map's radar picture (BAR type 0x0a, the one area script op 0x0e names; 99 none) with its remaster image, `radar.tm2`'s frame and Kingdom Key cursor; a 96 × 96 square in the top right, alpha 0x60; the picture stays and the cursor moves for the shipped 96-pixel views. Drawn while the save's config bit 3 (Navigation Map) is set and no forced battle runs. No enemy or chest markers (the executable draws none).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (a clean export of `HEAD` plus this change; the shared folder held other threads' unfinished work) | PASS |
| `cargo test --locked -p audio -p data -p visual -p main` (new: popup centring, counter groups, ease, info bar scissor, radar layout and header) | PASS |
| Unattended `--prize-tour` (arena) and a 460-tick `--autoplay` in tt06 with the release build (captures under `%LOCALAPPDATA%\KH2FinalRewrite\research\field-hud-20261107\runs\`) | PASS: NEXT LEVEL and OBTAINED MUNNY! stack at the top left, the EXP number rises at the kill; in tt06 the navigation map shows the room with the cursor moving and turning with Sora. The information bar was not raised (no mission in either room). |
| Against the installed game | NOT RUN |

## Uncertainty

- The popup's anchor is the enemy's TARGET shape; the executable's point kind 0x11 was not identified.
- The information bar's second sprite (group 2) is drawn under the text; its purpose and order are inferred.
- The radar's background piece (type 0x106) has no traced texture coordinates and is not drawn; the picture covers it. The cursor's pivot is taken as its centre.
- Which areas name which radar picture was not surveyed; op 0x0e's default 0 is taken.
- The radar files load on a thread at each area change; nothing measured the cost.

## Verdict

PASS for the build, unit checks and the two runs; the information bar on screen and the comparison with the game are NOT RUN.

## Next

A short field run with a kill, a munny pickup and a mission start to look at all five; then a side-by-side with the game for positions and timing.

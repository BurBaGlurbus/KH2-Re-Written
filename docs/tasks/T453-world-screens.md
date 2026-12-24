# T453 — World screens: Land of Dragons, Space Paranoids, Ansem's Study, Port Royal

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (issue #176). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T360, T452. Build identity: local `main` after `7bb7940` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on
read-only project copies (no MCP).

Private evidence (outside the checkout): `research\worldmenus176-20261107\worldmenus-spec.md`, its decompiles (`d\a`..`d\c`, `d\rows`, `d\fw`, `d\dis`), the row tables, ARD answer entries, placements and the 2LD dumps.

## What the executable does

FUN_1403aabe0 sends eleven signals to FUN_1402e4570, which picks a row of the menu-task table at 0x1405ba028 by the signal list at 0x1405ba140. The camp's own pause path hosts the row (FUN_1402e4800(10) → FUN_14031a810). Rows 3 (`mu_mi`, 0x4f), 4 (`tr_tm`, 0x57) and 5 (`hb_co`, 0x58) share one template: a list of 0x24-byte row records (groups, default cursor, label, three info lines, footer, the menu flags that show a row and those that grey it), a Yes/No confirm with No first, and NEW bits at save+0x49d8.

Row 9 (`ca_na`, 0x76) is Port Royal's helm: four destinations picked with Left/Right, a picture each, done marks, a "not accessible" message, then Go/Quit. On Yes or Go the row's answer (0x2f..0x31, 0x3c..0x3f) is raised as an ordinary signal once the screen is gone (FUN_1402f5e50), and the area's event entry turns it into the jump. Cancel raises nothing. The layouts are `file/us/<name>`, the texts in the world's message bar.

## Changes

- `visual::world_menu`: the row template with the three screens' tables (0x1405bb250.., 0x1405bb380.., 0x1405bb4a0..), and the helm (0x1405bb9c0..); their input, sounds and layers.
- `test_room::world_menu_room`: opening on the signal (refused while a menu is up), loading the 2LD and the world bar, the frame, the draw, and on close the NEW bits and the answer.
- The gate handler takes a world screen's signal to its screen, and an answer to `signal_jump` like any gate. Talk scripts' op 3 opens a world screen (the soldier in mu01, the helmsman in ca03/ca05).
- The same module holds the Coliseum's screens (#175, T454) and the job board (#174), on the same template.
- The screen keeps the clock running while the field is paused (as the shop does), so a tour's keys reach it.
- `area.rs`: `COMPUTER_SIGNALS`, which stood for the first row's answer, is gone; F_TR010's and F_EX000's gates keep their own signal.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt` on the changed files; `cargo clippy` for `visual`, `main` | PASS for these files (other sessions' `crowd.rs`, `drive_fx.rs`, `skateboard.rs` fail clippy on this tree) |
| `cargo test -p visual` world screens (5 new tests) | PASS |
| Ansem's computer (0x58) in tt06 (`wm1`): list, NEW badge, picture, "Transport here?" with Yes and No side by side, default No | PASS |
| Port Royal's helm (0x76) (`wm2`): Right to The Black Pearl, its picture and name, Go/Quit with Quit first, Cancel twice out | PASS |
| A row's answer taken to its jump in the world it belongs to | NOT RUN (tt06 has no entry for 60) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- Rows' text alignment and the confirm's layout (side by side, by the Left/Right keys) are inferred; the decompiler dropped FUN_1402f8db0's pitch.
- `mu_mi`'s soldier model (object 0x43f, MenuObj slot 0) is not drawn.
- `tr_tm`'s menu-flag-9 extras (the Light Cycle score and Triangle's Journal detour) are not built; nothing in 00progress sets flag 9.
- The helm's glove, the ship marker and the path LaySeq are not drawn; its NEW marks are kept in the save but not shown.
- FUN_1401dcbf0's music mode for rows 3 to 5 is not traced.

## Verdict

PARTIAL: the four screens open, list, confirm and answer; their extras above are open.

## Next

A run at each screen; the soldier model; the helm's marks and glove.

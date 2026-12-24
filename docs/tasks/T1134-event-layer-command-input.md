# T1134 — Enemy services: the HUD's layers and the command manager's input (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and the field HUD in the test room only; no gate moves. Prerequisites: T1133 (the command
manager's state in `reaction_command::State`). Build identity: local `main` at `301972c5` plus this change, Rust
1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's
uncommitted edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\t1_334_*`,
`t1_354_*`, `t1_356_*`; a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\cmd_b3c.txt`, `cmd_fd4\`, `cmd_fd4r.txt`, `cmd_ac2\`, `cmd_168\`: FUN_1403fd4c0 ..
FUN_1403fd760, FUN_1403ac280 / FUN_1403ac2a0, FUN_140168b50 / FUN_140168b70, FUN_14017b440 / FUN_14017b4a0,
FUN_140168c50 / FUN_140168c70); the script survey `survey-01.json`; the script listings
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\B_EX170_LAST.lst`, `N_EX690_TT_TUTOR_RTN.lst`; the runs
`enemy-rc-t1060\runs\xlay1` .. `xlay4` and, for comparison, the older `eh20F` / `eh20R`.

## What was left

#61: `event_layer_off` (1:354), `event_layer_on` (1:356) and `command_enable` (1:334) were forwarded and dropped.
The final Xemnas (B_EX170_LAST) calls the first two; a Twilight Town townsperson's script (N_EX690_TT_TUTOR_RTN)
calls `command_enable` on mission signal 39.

## What the game does

- The command manager (the class whose set-up is FUN_1403fd760) has an input switch: off sets +0x24 bit 0 and clears
  +0xb3c bit 0 and +0xc30 bit 0 (FUN_1403fd4c0, FUN_1403fd560, FUN_1403fd5a0); on is the reverse (FUN_1403fd520,
  FUN_1403fd5f0). Its update (FUN_1403fd690) runs the command menu's update (FUN_1403dd280) only while +0xc30 bit 0
  is set, and the reaction press (FUN_1403b2340) refuses every press while +0x24 bit 0 is set. The set-up starts it
  off and turns it on 15 frames later.
- 1:354 (FUN_140430690): FUN_1403ac280 hides the HUD's layers (FUN_140168b50: the command menu's layers;
  FUN_14017b440: layers 7..10; FUN_140168c50: the rest), then FUN_1403fd4c0 turns the manager's input off. 1:356
  (FUN_1404306b0) turns the input on (FUN_1403fd520) and the layers back (FUN_1403ac2a0).
- 1:334 (FUN_140430150): turns Sora's manager's input on (FUN_1403fd5f0 inline on the player's +0xdc0).
- The final Xemnas turns the layers off as his crowd laser's last capture of Sora ends (`crowd_laser_finish`), and on
  again later in his script.

## Changes

- `enemy_script`: the three services become `menu_switches`, in call order.
- `boss::requests`: each goes to `reaction_command::State::switch_menu` and is logged as `command_input`.
- `reaction_command::State`: `input_off` and `layers_off`. With the input off the reaction press gets
  `rc::Manager { no_input }`, the field deck (`room_simulate`) takes no presses and the L1 shortcut neither opens nor
  takes a slot. With the layers off the field HUD sheet is not composed (`screen_compose`).
- `[Tour setup]` `KH2RW_TOUR_CAPTURE_TICKS=<tick>,...`: the enemy combat tour's shots at these ticks.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| eh20 final Xemnas, `KH2RW_TOUR_ACTS=atk_crowd_laser` with Triangle mashed and Attack every 6 ticks (`xlay2`..`xlay4`) | PASS. 1:354 at 2581, after the crowd laser's last deck pick (2575, the same tick as in the older `eh20F` / `eh20R`). The shot at 2560 shows the HUD with Reflect on the deck; at 2620 no HUD. After 2581 no attack starts and no denied sound plays |
| `event_layer_on` and `command_enable` | NOT RUN: the run ends before Xemnas turns the layers on, and the townsperson's signal 39 was not raised |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The manager at the player's +0xdc0 and the global one FUN_1403fd4c0 uses (DAT_142ae80a0) are taken to be the same
  object here; one switch serves both.
- The layers are hidden as one: the field HUD sheet holds them all, and the room draws its debug line on it too.
- The menu's reset on input off (FUN_1403dd510 on +0xbe8) and the reaction slot's (FUN_140408b90) are not done; the
  deck keeps its cursor.
- The set-up's 15 frames with the input off are not built.

## Verdict

PASS for the change: the final Xemnas's script hides the HUD and stops the commands.

## Next task

#61: `sheet_set_attack_level` (1:358, N_CM020_BTL), the TR prize container, the other stubs.

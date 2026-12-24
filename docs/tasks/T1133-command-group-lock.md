# T1133 — Enemy services: a script's locked command groups (Lingering Will's seal) (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and the field command menu in the test room only; no gate moves. Prerequisites: the
reaction-command search (`player::reaction_command`, which already read mgr+0xbe4 as `Sora::group_lock`), the
field command menu's colours. Build identity: local `main` at `663596a8` plus this change, Rust 1.99.0 Windows MSVC,
a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): the trap bodies `research\enemy-ai-20261016\out\traps-all\traps\t1_365_*`,
`t1_366_*`, `t1_334_*`, `t1_354_*`, `t1_356_*`; a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\cmd_be4.txt`, `cmd_27d0\`, `cmd_29c0\`, `cmd_b3c.txt`, `cmd_fd4\`, `cmd_fd4r.txt`,
`cmd_ac2\`: FUN_1403f29c0, FUN_1403f27d0, FUN_1403fd4c0 .. FUN_1403fd760); the script survey `survey-01.json`; the
script listing `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\B_EX420.lst`; the 03system `cmd` table of the
install; the runs `enemy-rc-t1060\runs\will1` .. `will3`.

## What was left

#61: `command_disable_group` (1:365) and `command_enable_group` (1:366) were forwarded and dropped. Only Lingering
Will (B_EX420) calls them, for his seal.

## What the game does

- 1:365 (FUN_140430230) sets bit `group` of the command manager's +0xbe4; 1:366 (FUN_140430250) clears that bit, or
  the whole word for group 0. The manager's set-up (FUN_1403f27d0) clears it.
- FUN_140401d60 asks FUN_1403f29c0 for each command: a command whose `cmd` +0x2e group is not 0 and whose bit is set
  shows dimmed (5) and cannot be used. In the `cmd` table group 1 holds Attack (1), Wisdom's Shoot (0x16d) and some
  reaction commands; group 2 holds Magic (2), Items (3), the spells and the items.
- Will's hit callback: when his attack 2050 (`atk_rod_attack`) hits Sora with no seal on, he shows mission
  information 21627, sets W12 and locks group 1; 2051 (`atk_rod_magic`) sets W16 and locks group 2. The seal's thread
  waits while its flag holds and then calls 1:366 with 0. Breaking the seal (mission information 21628) clears the
  flag.

## Changes

- `enemy_script`: the two services become `command_groups` (lock or not, group) in call order.
- `boss::requests`: each is applied to `reaction_command::State::group_lock` (`lock_group`, 1:365/1:366) and logged
  as `command_group`. The state is built with the room, so it starts clear as the manager's set-up leaves it.
- `reaction_command`: the search's `Sora::group_lock` reads the state; `group_locked` answers FUN_1403f29c0 for a
  command.
- The field menu (`room_simulate`): Attack (1, or Shoot in Wisdom), Magic (2, not Limit Form's Limit row) and Items
  (3) show 5 while their group is locked, so a press is refused with the denied sound. The L1 shortcut rows
  (`shortcut_menu`) do the same. `drive_room::SHOOT` is now public for this.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| dc07 with Will on his own (`will1`, 3600 ticks) | No 2050/2051 hit landed, so no lock: as the script asks |
| dc07 with `KH2RW_TOUR_ACT_SWEEP=240 KH2RW_TOUR_ACTS=atk_rod_attack,atk_rod_magic` (`will2`) | PASS. Attack 2050 hits at 346 and group 1 locks (mask 2); later 2051 hits do nothing while the seal holds. Captures at 320 and 600: Attack white, then grey |
| The same with Attack pressed every 8 ticks (`will3`, 1000 ticks) | PASS. Before 346 two hits land; after it every press plays the denied sound (181) and no hit lands |
| Breaking the seal (1:366 with 0) | NOT RUN: the tour never breaks it |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Rows the menu takes from elsewhere (a limit's, a summon's or an enemy's deck) are not dimmed by the lock here.
- `command_enable` (1:334, N_EX690_TT_TUTOR_RTN) and `event_layer_off` / `event_layer_on` (1:354 / 1:356, the final
  Xemnas) turn the manager's input off and on (+0x24 bit 0, +0xc30 bit 0); nothing in the room turns it off yet, so
  they stay unbuilt.

## Verdict

PASS for the change: Lingering Will's seal greys Attack or Magic and Items until it ends.

## Next task

#61: the manager's input switch (1:334, 1:354, 1:356), `sheet_set_attack_level` (1:358), the TR prize container.

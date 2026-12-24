# T1107 — Xigbar's Break (491) and 598 come in his scope act (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: combat (P19 work); no gameplay gate moves. Prerequisites: T445 (Warp Snipe's return shot), T1063. Build
identity: local `main` at `9799c555`, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder
outside the checkout (another thread's uncommitted made-cutscene and player edits were in the working tree). Source:
the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): the script listing `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\
B_EX140.lst`; the runs `enemy-rc-t1060\runs\xigS1` and `xigN1` (`bossrun.sh eh 10 57 229`).

No code changes: this record says where the two commands come from and shows them taken.

## What T445 and T1063 left

Break (491) is a REACTION shape in Xigbar's collision group 5, and 598 is a group-6 shape. T445 found no motion and no
trap that turns those groups on, and the level-50 run `eh10A` (3,000 ticks) offered neither.

## What the script does

T445 searched the listing for `trap_` names. The calls that switch collision groups are named `method_obj_…`
(1:52 enable, 1:53 disable, 1:54 reset), and Xigbar's script makes them:

- The act `scope_start` runs a state machine with the scope camera (`camera_begin_scope`). In its state 1, it changes
  the scope picture, plays a sound and enables group 5. Group 5 is reset after 30 time units, when the shot is fired,
  or when the state ends.
- A later state enables group 6.
- 491's handler then starts the chain whose shot (attack 1738) carries 598.

The fight reaches `scope_start` in two ways:
- it is pushed after `battle_start` when the unit's argument 1 is not 1;
- otherwise it starts on the second time a counter (W824) reaches its turn; on the first time, `atk_ultima_shot`
  starts instead.

`eh10A` ended at 3,000 ticks, just after the first `atk_ultima_shot`.

## Checks

| Check | Result |
|---|---|
| eh10 btl57 map 229, bosses on, Sora mashing the reaction button, `KH2RW_TOUR_ACT_SWEEP=600 KH2RW_TOUR_ACTS=scope_start` (`xigS1`, 2,400 ticks) | PASS. Each `scope_start` reaches its picture change. 491 is offered the next tick and taken (685/691, 1290/1291, 1890/1892), and Sora plays capture 252. 598 is then offered and taken (725, 1325, 1926), and he plays captures 253 and 255 |
| The same fight left to its own script (`xigN1`, 6,600 ticks) | PASS. The acts run battle_start, …, atk_ultima_shot (3000-3900), atk_drop_shot, atk_charge_shot (Warp Snipe 492 taken at 5362, its return shot 597 at 5438), atk_shot, then `scope_start` from 5700. 491 is offered at 5995 and taken at 6012; 598 is offered and taken at 6046 |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- What 491 and 598 do on screen (the shot's path, the damage to Xigbar) was not compared with the installed game. Only
  the offers, the presses and Sora's capture motions were logged.
- Group 6's state was not followed step by step; 598 was offered on the attack's shape each time.

## Verdict

PASS: Break (491) and 598 are offered and taken in Xigbar's own fight once his scope act runs. Nothing was missing in
the code; the earlier runs ended before the act came.

## Next task

#190's other items. The other open bosses' scripts should be searched for the `method_obj_…_collision` calls too.

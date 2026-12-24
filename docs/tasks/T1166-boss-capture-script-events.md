# T1166 — Captured motions run their script events on the captor, and Twilight Thorn's reaction commands land (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("keep working through github issues").
Gate: the story chain's Day 3 boss (tt34) and any area boss that captures Sora; no gate moves. Prerequisites: T1162,
T1163 (the chain to tt34), the boss captures (T206, T439). Build identity: local `main` at `36923406` plus this change,
Rust 1.99.0 Windows MSVC, a release build (another thread's uncommitted edits were in the working tree; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_14040dd70 (frame trigger 7), FUN_1403d85e0, FUN_14042ca20
  (`obj_hook`), FUN_1403d76d0, FUN_1403e1840, FUN_1403c6cc0 (`obj_motion_capture`), FUN_1403c64a0;
- B_EX100's script listing (trigger 11 for reaction 345, trigger 17, the hook thread at 295);
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\tt34c` .. `tt34m` (`chain.sh`, tt34 program 157,
  `--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1`); `tt34f`, `tt34h`, `tt34j`, `tt34l` used temporary prints that are not
  in the change.

## What was left

In tt34 Twilight Thorn (B_EX100) offered its reaction commands and Sora took them, but its HP never moved from them:
in T1163's runs it lost only the few points of Sora's combo hits, so the mission never ended.

## What the game does

- Reaction 345 runs B_EX100's trigger 11, which hooks an action thread on Sora (`obj_hook`, entry 295). The thread
  captures Sora into the boss's slots 252..261 one after another, each waiting for the capture to end.
- `obj_motion_capture` (FUN_1403c6cc0) plays the slot on the victim with the captor as the clip's owner
  (FUN_1403c64a0's first argument). The clip's frame events then run on the captor: frame trigger 7
  (FUN_14040dd70) is the captor script's trigger 17 with the captor's handle and the trigger's two parameters.
- B_EX100's trigger 17, kind 2, makes ATKP 1305, 1306 or 1307 with the player as owner and strikes the boss itself
  with it (`attack_strike`, 2:17), then frees it.

## Changes

- `boss`: the captured slots' frame-trigger-7 events are kept by clip id when Sora's kit reads the captures
  (`capture_script_events`). A boss whose captures reached the kit after it spawned (an area's boss: `area_captures`
  rebuilds the kit) learns the capture lengths and events on the first tick they are there. Before this change such a
  boss's captures had no length, ended on the next tick, and its hook thread ran through all ten slots in 20 ticks.
- `enemy_script`: a capture of Sora starts a clock in the captor's brain. While the host still plays that slot on
  Sora, each tick fires the slot's trigger-7 events that the clock passed as the captor's trigger 17. An
  `attack_strike` whose target is the brain's own object is kept with the strikes on the room's enemy.
- `enemy_battle_hits`: those strikes land on the battle actor itself (`enemy_strike_volumes`): one volume on its first
  body shape that is on, for that actor only, with Sora's attacker numbers (the attack's owner).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `tt34k` and before: tt34 program 157, `--enemy-combat-tour`, 9000 ticks | FAIL before: no 1305..1307 hit; captures two ticks apart |
| `tt34m`: the same with this change | PASS. Captures last their clips (253 at 803, 259 at 1229, ...); 1305 hits for 12 at 1530, 1306 for 12 at 1894, 1307 for 24 at 3682; HP 300 to 206 by 9000 |
| `tt34o`: the same with `KH2RW_TOUR_LOW=1500 KH2RW_TOUR_LOW_PERCENT=10 KH2RW_TOUR_RC_MASH=1` | PASS. 1305 at 1528, 1306 at 1888, 1307 at 3669 takes the last 24 HP; mission end with code 16 at 3670, event 315 at 3858 jumps to tt00 with programs 51 |
| Other bosses' captures with trigger 7 | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The capture clock counts the brain's ticks from the capture's request; the host starts the clip on the same tick, so
  an event could fire a tick apart from the game's.
- Only kind 7 of a captured clip is carried out on the captor; its other frame events and its ranges still are not.
- The strike's volume is the actor's first live body shape: the game's direct strike tests no shape.

## Verdict

PASS at run level for the strikes and the fight's end (with the tour's low-HP setup).

## Next

#189: tt00 program 51 after event 315 (the next stretch of the chain).

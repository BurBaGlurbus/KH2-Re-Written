# T463 — Space Paranoids: riding the Light Cycle

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project thread (GitHub issue #169). Gate: Light Cycle ride; no final gate is inferred.
Prerequisites: T460 (player classes), T450 (the minigame starter keyed by mission). Build identity: local `main` at `6d3175e` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\world-players-20261107\lightcycle\lightcycle-spec.md` (and `nmplayer-spec.md`), with decompiles in `dc1\`, `vt\`, `c3\`, `c4\` and the tr02 ARD and mission files dumped in `files\`.

## What the executable does

- tr02's battle programs register missions 0x32 (TR02_MS102A), 0x33 (MS102B) and 0x34 (MS102_FREE) with ARD op 0x15; their area load calls FUN_1403fc530, which for those keys builds the `tr_cy.2ld` turn prompt (FUN_14040c4e0). Their spawn groups `b_99` / `b_97` place object 0x5f5 (P_EX100_TR_LIGHTCYCLE) directly; FUN_1403df930 hands a type-0 object to the player factory, which makes it a `YS::TRPLAYER`. Nothing rewrites the player id.
- TRPLAYER's init (FUN_140402fe0) makes and carries F_TR140 (0x654, the cycle), plays motion 0x2c and starts `ACTION_LIGHTCYCLE` (0x17). The movement block is PRTY record 54 (walk 12, run 50).
- The move request takes only the stick's sign along X (slot 37, FUN_1404034b0): ±1 at walk speed. Each tick FUN_1404216e0 adds the run speed forward and picks the lean motion (0x97 left, 0x98 right, 0 straight, blend 12); FUN_1404215d0 keeps 0.8 of last tick's forward speed and turns the vector by the facing. Motions 0x10 and 0x2c hold the cycle still.
- The HUD offers a left or right turn; L1/L2 or R1/R2 take it (player obj+0xe18 = 1 / 2), and slot 4 (FUN_1404030c0) turns the facing by 90 degrees at once. The mission scripts ask for the offer (FUN_14040c4b0 / FUN_14040c550) at points of the course.
- A wall met head-on (the push against the facing beyond 150 degrees) starts the "dead_crash" entry; a glancing wall is harmless except in motions 0x1f, 0x20 and 0x8c..0x96. Death (slot 22, FUN_140403300) plays 0x1e and starts the game over, or raises signal 0x5a while `DAT_142a11400` bit 17 is set.

## Changes

- `player::light_cycle`: the missions and the place's player object, the ride's forward speed, sideways request, lean motion and world displacement, the quarter turn, the crash test, with tests.
- `player::Player`: `cycle_tuning` and `cycle`; with the cycle's tuning set, `tick` rides instead of walking; a crash plays 0x1e and the rider counts as dead.
- `test_room`: an area whose mission is one of the three makes object 0x5f5 the room's player, as its spawn group does; `drive_room` then rides on the kit's PRTY 54 speeds from motion 0x2c, loads the rider's motions and lets a crash reach the game over.
- `world_player_tour` [Test]: `KH2RW_WORLD_PLAYER_TOUR=17,<area>` steers left and right.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` on the changed files; clippy in a private copy of `main` with only this work | PASS |
| `cargo test -p player --locked --lib` (ride, strafe, quarter turn, crash, the place's player) | PASS |
| Unattended tr02 run, rider worn by the tour (`kh2-wp-out\tr2`, `tr3`) | PARTIAL: the class is `LightCycle`, the rider steers and leans (0x97/0x98); with the room's params it rode at 8 (fixed: PRTY 54 from the rider's object), then it held the start motion 0x2c, which only the mission script ends |
| The same with the tour releasing 0x2c at tick 600 (`kh2-wp-out\tr4`) | PASS: the forward speed eases 0 → 29.5 → 44.6 → 49.4 → 50, the stick leans (0x98) and moves it sideways at 12; it rode on into tr02's exit and the room changed |
| Against the installed game | NOT RUN |

## Uncertainty

- Whether the facing follows the sideways velocity is decided by base code not traced; the ride here strafes without turning except at the prompts.
- The wall push is the room collision's push-back, not the exe's contact vector obj+0xa78 [I]; "dead_crash"'s entry is taken as the death.
- The prompt HUD (`tr_cy.2ld`) is not drawn, and nothing offers it: the mission scripts' calls are not decoded. The cycle body F_TR140 is not drawn on the rider. The enemy riders' steering (FUN_140421940) is not joined to this ride. The clear rules (MS102A's counter of 5) need the mission script.

## Verdict

PARTIAL: the ride, its steering, the quarter turn and the crash follow the executable; the HUD, the prompts' offers, the cycle body and the clear are open.

## Next

Decode tr02's mission script (BDX type 3) for the prompts and the counter, then draw `tr_cy.2ld` and F_TR140.

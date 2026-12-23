# T1531: A script's direct strike on Sora counts though the script drops it at once (#221)

- ID: T1531
- Gate: P11 story progression (#221)
- Owner: Claude for burba (story thread)
- Prerequisites: T1527 (the played fights that show it)
- Build/source identity: local main at 6903fe29 plus T1527's test aid and this change; the supported
  Steam KH2 Final Mix exe for the reading
- State: DONE 2026-12-22
- Evidence: private story folder (`kh2-story-rescue-20261222`): `runs/try3` step 240 (before),
  `runs/try4` (after), the door's script in `scripts/fbb080.txt`

## Fault

A living door of Beast's Castle (F_BB080) swallows Sora and throws him out with an attack its script
applies to him directly (`attack_strike`, 2:17) and frees in the next line (2:13). In the rewrite
the strike was looked up in the attack list after the script's tick, found gone and dropped. Sora
stayed in the swallowed motion for the rest of the fight (step 240, from tick 3320 to 18000).

## Change

`game/enemy`: the `AttackStrike` event carries the attack as it struck. `test_room/enemy_script.rs`:
the strikes on Sora are taken from the event, not from the list later. The original applies the
strike inside the call (`FUN_1404328e0`), so what the script does next does not matter.

## Checks

| Check | Result |
| --- | --- |
| The door's `atk_swallow_hit` and `atk_spew_blow` in its script | PASS, read whole |
| Scripts of the 72 enemy models the story's fights loaded, for 2:17 on another object freed at once | the door, and M_EX800_MU of the Land of Dragons (step 316) |
| Step 240 by play, before | Sora stays in the swallowed motion from tick 3320 on; the strike (ATKP 517) never lands |
| Step 240 by play, after | PASS: swallowed at tick 3320, struck by ATKP 517 for 8 at 3419, on his feet at 3503; the same each later time |
| Step 316 by play, after | NOT RUN yet (won by play before this change); under T1527 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS: no new warning |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand | NOT RUN |

## Verdict

PASS at run level for the door. Next: T1527, the fights.

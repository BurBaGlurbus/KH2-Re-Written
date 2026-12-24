# T1533: A failed mission ends in the game over (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1533 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T807 (the failure overlay), T1527 (the played fight that shows it) |
| **Build/source identity** | local main at 86e22c3c plus T1532 and this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | DONE 2026-12-23 |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/main1` step 282 (before), `runs/demyx1` and `runs/cont1` (after), the routines in `dec3`, the menu rows by `slct.py` |

## Fault

Demyx in Olympus Coliseum (step 282) has to lose 100 of his water forms within a timer. Out of time,
his mission calls `trap_mission_failed`. In the rewrite the failure's sound and overlay played and
then nothing came: the fight went on without its mission for good (failed at tick 4962, still there
at 30000), and beating Demyx after that ended nothing. Every mission that can be lost by its script
had this.

## What the original does

- `FUN_1403a3800` plays the record's sound, starts the failure overlay, and with an overlay or an
  entry of the area for signal 8 leaves the mission in state 4 with code 8; without either it goes
  straight to the game over.
- When the overlay is over, `FUN_1403a35c0` calls `FUN_1403a3540(8)`: missions of the kinds 2, 25 and
  32 open pause definition 0x1a; else signal 8 goes to the area's entries (`FUN_1403aabe0`), and one
  that answers takes over.
- With no answer `FUN_1403a3910` tears the mission down and starts the game-over task
  `FUN_1403fc7a0`: mode 1 (`FUN_1403fcb10`: sound 0x33, no death event, no roll for Mickey, the
  ordinary Continue / Load Game list), or for the kinds 2, 0x1e and 0x23 mode 3 (`FUN_1403fcad0`:
  sound 0x13, pause definition 0x21, whose two rows are results 4 and 3).
- The task waits until the fade the overlay began holds (`FUN_1403fcec0` state 2). Fades step with
  the unscaled frame, so it fills while the overlay slows the game.
- Continue loads the room again at its last entrance (`FUN_1403fcbe0`), and so its mission.

## Change

- `test_room/boss.rs`: `fail_over`, the steps above; the failure overlay's fade is a fade object of
  its own on unscaled ticks.
- `game_over.rs`: the game over of a failed mission (mode 1); Continue in a room with a mission loads
  the room again, after Sora's own fall too. Before, the fighters were put back but the mission's
  script, timers and counts went on from where they were.
- `mission_choice.rs`: definition 0x21.
- Test aid (T1527): a failed mission is a lost try, `failed`; the test player keeps away from an
  enemy's ground slams, runs until it is near before it strikes, and has four tries.
  `KH2RW_STORY_CONTINUE=1` goes on by Continue instead of leaving.

[U] Under definition 0x21 the original shows Sora's game-over model; here the list stands over the
field. A mission a code mod starts is left to its mod. Load Game on the list still does nothing
(#32).

## Checks

| Check | Result |
| --- | --- |
| The routines above | PASS, read whole |
| Step 282 by play, before | failed at tick 4962, no end by tick 30000 |
| Step 282 by play, after | PASS: out of time at 4962, overlay over at 5003, the game over's list up 3 ticks later |
| Continue (`KH2RW_STORY_CONTINUE=1`, the time-out raised at tick 500) | PASS: list, Continue, the room loads again, the mission starts anew and its count is back at 100 |
| The signal-8, 0x1a and 0x21 branches | NOT RUN in play |
| The picture and the sound beside the original | NOT RUN |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS, on an export of the commit alone |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand | NOT RUN |

## Verdict

PASS at run level for the ordinary game over. Next: on through T1527's list.

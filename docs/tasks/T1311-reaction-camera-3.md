# T1311: camera 3 of a reaction command watches the target holder's actor (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (bosses' reaction commands), follows T436 and T439. |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T436, T439, T441. |
| **Build/source identity** | local main after 9660750a; installed Steam KH2FM PC exe, selected source validated at every run (source manifest 02). |

## Why

T436 left camera 3 of a command row (Dragoon's 113 and Xaldin's 647, both "Jump") as "not done": the room took
its object to be the actor whose first TARGET point sat within 1 unit of the selected point [I]. In run `xa2`
Xaldin's Jump ran three times with camera 3 while the target holder held Xaldin, and the camera never moved: his
held point was not his first one.

## What the executable does

- FUN_1403aa180 (the leader's camera for an executed command): camera 1 watches the command's target
  (`+0xdd0 + 0x10`); camera 3 watches `*(+0xdc8) + 4` when FUN_1403bde30 says that handle is still good. Both call
  FUN_140176310 (camera mode 3).
- Sora's constructor (FUN_1403a7a40) points +0xdc8 at DAT_142a11208, which the static init (FUN_140024560) builds
  with FUN_1403dcb30. That is FIELD_COMMAND (DAT_142a10620) + 0xbe8; the field command's update (FUN_1403fd690)
  runs it through FUN_1403dd280, whose states 1 and 2 (automatic and locked) FUN_1403dcd70 keeps and which
  FUN_1403dd510 empties. It is the target holder: +4 is the held object and its TARGET point.
- So camera 3 watches whatever the holder holds, locked or not, and nothing when it is empty.

## Changes [Rewrite]

- `reaction_command::tick` reads the room's target holder (`enemy_target::Targeting`, already the port of
  FUN_1403dcd70 / FUN_1403dd280) and passes its actor to `carry_out`; camera 3 watches that actor if it is still in
  the room. The point-distance guess is gone.
- `reaction_executed` logs the row's camera and the watch it left.

## Runs

Private: `kh2-issues-out/pass-20261215/runs` (`bossrun.sh bb 15 82 97`, bosses on, `KH2RW_TOUR_SORA_HP=999`,
`KH2RW_TOUR_GUARD=6`, 3600 ticks).

| Run | Build | Result |
|---|---|---|
| `xa1` | before, no guard | Learn (649) offered six times while Sora was in Hurt frames 0..2, never taken (range 14 starts at frame 8) |
| `xa2` | before, guarding | Learn taken five times, Jump (647) carried out three times with camera 3; watch `None` each time |
| `xa3` | after | Jump carried out eight times; six with the holder on Xaldin watch him (`Actor(1)`), two with the holder empty leave the camera as it was |
| `dg1` | after, Dragoon roster | no command: Dragoon's 113 comes from a teamwork script the 720-tick roster slot did not reach |

## Checks

- rustfmt --check on reaction_command.rs: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none cover this; the runs are the check.

## Uncertainty

- Nothing was compared with the installed game running.
- FUN_1403bde30 also accepts a held point whose owner still has the point when the object handle is gone; the room
  only checks that the actor is still there [I].
- The exe makes FUN_1403aa180's call for every command FUN_1403d6fc0 runs; the room makes it only for commands on
  battle actors, as before [U].
- Dragoon's 113 was not reached.

## Verdict

PASS at build and unattended-run level for camera 3 on Xaldin's Jump. Dragoon's Jump NOT RUN.

## Next

#190's other items: Merge (B_EX400), the follow-up motions of Will's 722/723, the eh19 chain after 561, Riku's side
at the final Xemnas.

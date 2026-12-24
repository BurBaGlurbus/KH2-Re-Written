# T1253: A used Triangle prompt is let go once Sora can act again (#208)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1253
- Gate: the reaction command slot's behaviour; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass; the owner reported the prompt hanging until a jump or an attack)
- Prerequisites: T211 (the reaction command search and slot)
- Build/source identity: local `main` at `36a88894` plus this change. The release `KH2RW.exe` was built from it on
  2026-12-10. The selected Steam KH2FM build was validated at each run. The install was only read.
- Private evidence (outside the checkout): the private research folder's `issues-pass-20261210\out`:
  - `g100`: FUN_1403a89a0 and FUN_1404081c0;
  - `g101_dispdd8.txt`: every +0xdd8 access;
  - `g102`, `g103`: FUN_1403aaa40, FUN_140408bd0, FUN_140408520 and FUN_1403a92c0;
  - `g105`, `g106`: FUN_1403b2340 and FUN_1403b22d0;
  - `g110`..`g113`: FUN_1403ba4c0, FUN_1403baad0, FUN_140402120, FUN_1403d7f30 and FUN_1403bfb30.

  Runs: `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\tri-npc0`, `tri-npc2`, `tri-save0`, `tri-save1`.

## What the game does

- A Triangle press takes the shown command:
  - FUN_1403b22d0 queues it as the manager's request.
  - FUN_1403b2340 marks the request as Triangle's (manager +0xc bit 4).
  - FUN_1403a89a0 runs the request on Sora. It holds the command in +0xdd8 unless the record's flag bit 9 is set.
- The search (FUN_1404081c0) offers the held command first: priority 0xc9, mode 8.
- The hold ends when:
  - another source is stored (FUN_140408bd0);
  - Sora makes his next request (FUN_1403a89a0);
  - Sora is reset or KO'd (FUN_1403a7330, FUN_1403a81c0);
  - Sora can act again: his update (FUN_1403a92c0) clears it on every frame where FUN_1403bfb30 holds. That test is his class's vt+0x78 and an ANB range 0..2 over his motion frame (+0x18c & 0x1c).
- The rewrite had every ending but the last.
  - Talk (0x1f, flags 0x8093) and Save (0x37, flags 0x8012) start no motion of Sora's.
  - So they stayed held at 0xc9 until his next action.
  - Held, they outranked every other shape's prompt, which sits at 0x64.

## Built

- `test_room::reaction_command::tick` lets go of the hold once Sora is in a command range 0..2 (`in_command_range`, the test boss.rs already uses for FUN_1403bfb30). His class's vt+0x78 is a bare `ret`, taken as true, as in boss.rs.
- The run log's `reaction_offer` event is now written when the offer's source or mode changes, not only its command.
  `offers_seen` still counts command changes only.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` (touched file); `cargo clippy -p main --all-targets --no-deps -D warnings` | PASS |
| `tri-npc0` (before the fix, same log): `--npc-tour` with `test-room-talk-02.json`, Talk at tick 60 | The used Talk is held (mode 8, priority 201) from tick 61 to the end of the run at tick 420 |
| `tri-npc2` (after): the same run | No hold. Talk is offered again as the NPC's shape when the talk ends (tick 151) |
| `tri-save0` (before): `--save-point-tour` with `test-room-tt-a9.json` | Save is held (mode 8) for ticks 608..610 after the menu. [I, from the code] The heal stops while it is held: it runs only while Save shows usable (mode below 4) |
| `tri-save1` (after) | No hold. Save stays shown as the save point's shape |
| Enemy reaction commands, chests | NOT RUN. A chest's command was already let go at once. An enemy's command keeps its hold while the motion it started plays |
| Hand play, and a comparison with the installed game | NOT RUN |

## Uncertainty

- FUN_1403ba4c0 is not translated. It is the test that stops the search entirely: Sora dead (+0x9b8 bit 2), not posed (bit 10), +0x120 bit 6, +0x18c bit 27, FUN_1403baad0, and his entry's flag bit 13. `Sora::disabled` is never set, so the slot can show where the game shows nothing.
- The order of FUN_1403a92c0's clear and FUN_1403a89a0's hold within one exe frame is not traced. The room lets go at the start of the next tick, so a command that starts no motion can show held for one frame.
- The owner's "overall buggy" may cover more than the hold. Only the hold was found and fixed here.

## Verdict

PASS at run level for the hold. #208 needs the owner's hand check of the prompt's feel.

## Next

Translate FUN_1403ba4c0 into `Sora::disabled` once its flags (+0x120 bit 6, +0x18c bit 27, FUN_1403de250, FUN_14038ee40) are mapped to the room's state.

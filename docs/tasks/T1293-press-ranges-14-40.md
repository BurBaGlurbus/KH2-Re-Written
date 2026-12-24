# T1293 — Sora's motion ranges 14 and 40 in the reaction press (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1293 |
| **Gate** | G-BATTLE (reaction commands), no gate advanced |
| **Owner** | Claude (issues pass, 2026-12-14) |
| **Prerequisites** | T1061 (the press test FUN_1403ba070), T1063 (left this as blocked) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite on local main after T1292 |

Private evidence: T1061's decompile of FUN_1403ba070 and FUN_14040d810. The census of Sora's ranges is `%USERPROFILE%\kh2-issues-out\pass-20261214\runs\sora-triggers.txt` (`motion_triggers` on P_EX100, slots 0..400). The command flags are in `rc-inventory.txt` (`reaction_inventory`).

## What the original does

FUN_1403ba070 decides whether Sora may take a reaction command now (T1061). Two of its inputs come from motion ranges that the room did not keep:

- Range 14 (FUN_14040d810 case 0xe) sets `+0x18c` bit 19. While it holds, a row with flag bit 8 (0x100) is taken, before the lockout and window tests.
- Range 40 (case 0x28) sets `+0x18c` bit 30. While it holds, no row is taken, apart from a command the motion takes directly or a chain.

From the census:

- Range 14 runs from frame 8 to the end of 35 of Sora's first 400 slots: 22, 30, 34, 38, 42 ... 78 (every fourth), 162–172, 218–292. These are his hurt and blow motions.
- No slot in 0..400 has range 40.
- Nearly every enemy command row has flag bit 8: 0xb913, 0x9913 and 0xb91b all do. So in the game, Sora can take an enemy's reaction command once he is 8 frames into being hit.

## Before

`clip_for` kept neither range, so `sora_actor` left `bit19` and `bit30` false. A press during a hurt motion was refused unless another window allowed it.

## Changes

- `clip_poses::clip_for` keeps ranges 14 and 40 in `Clip::windows`. Every reader of that list picks ranges by id, so nothing else changes.
- `reaction_command::sora_actor` sets `bit19` from range 14 and `bit30` from range 40. `rc::can_act` already had the rule.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --release --locked`; rustfmt on the two files | PASS |
| Census of which motions carry the ranges (above) | PASS |
| A run with Sora hit while a command is offered, then pressed | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- Range 40 is not on any of Sora's first 400 slots. It may be on his other slots or on Drive forms' sets, which were not listed.

## Verdict

PASS at build level; the run is NOT RUN.

## Next

#190's other items: Merge (B_EX400), B_EX420's deck motions, Zexion's book, the eh19 chain after 561, Riku's side at final Xemnas, camera 3.

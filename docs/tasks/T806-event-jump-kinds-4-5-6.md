# T806 — Event jumps: kind 4's Hollow Bastion target, kinds 5 and 6 (#25)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T806 |
| **Gate** | G-STORY (area events and their jumps), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 2) |
| **Prerequisites** | T364-T368 (story signals and jumps behind `KH2RW_STORY_EVENTS`), T500 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): the disassembly of FUN_1403a46e0 in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\dis\`; the decompiles of FUN_1403a46e0 (`research\byte-match-20261025\ghidra\camp-03`), FUN_1402e4950 (`research\coliseum175-20261107\d\c5`), FUN_140154dd0 (`research\issues-20261101\events\g\d10`), FUN_140154ee0 (`research\game-over-20261016\out\d20`); `research\issues-20261101\events\events-spec.md` §2.2.

## What the original does (FUN_1403a46e0, the jump at an event's end or a gate)

- **Kind 4**, when flag 0x1071 is set, 0x1072 clear and one of 0x140f, 0x1822, 0x200b set: the target is world 4 (Hollow Bastion), area 0, entrance 0 (0x1403a47cd writes the word 4 at the place and R15B, which is 0, at its entrance; programs stay -1). The jump's own world is kept in DAT_142a0ffc0 for the next kind-4 map jump. The earlier reading, "area and entrance 0xff", came from the decompiler's CONCAT53 and was wrong.
- **Kind 5:** FUN_1402e4950(0xf, -1), menu mode 0x0F: the ending screen.
- **Kind 6:** FUN_140154dd0(0) makes a task (FUN_140154ee0) that fades the screen out over 15 frames (FUN_140156ce0(fade, 0xf)), waits for the fade to reach state 4 and ends the game mode (FUN_140150a90's vtable +8).

## Changes

- `area::SignalJump::{Ending, EndMode}` read from kinds 5 and 6; `world_map_place` gives kind 4's Hollow Bastion target where it used to keep the world map.
- `test_room::story_events::leave_mode`: kind 5 hands the save over and starts the `ending` part (after the entry's event, through `--ending`, when there is one); kind 6 fades the screen to black over 15 frames and hands over to the title (after the entry's event, through `--then-title`, when there is one). A gate's jump of either kind does the same (`room_simulate`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --locked` | PASS |
| A run that reaches a kind 4 / 5 / 6 entry | NOT RUN (no installed entry using them was located in this pass) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] DAT_142a0ffc0, the world a kind-4 jump keeps for the next map jump, is not kept.
- [I] Kind 6 after an event: the event plays, then the title.
- [U] Which installed area entries use kinds 5 and 6.

## Verdict

PASS for the trace and the change at build level; no run reached these jumps.

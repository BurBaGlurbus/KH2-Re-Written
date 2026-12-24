# T820 — The Light Cycle rider's button commands (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T820 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 8) |
| **Prerequisites** | T540, T811 (the race start, turns, enemy riders, crash) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125c` |

Private evidence (outside the checkout):
- TRPLAYER's vtables (`YS::OBJ/STDOBJ/BTLOBJ/PARTY/PLAYER::VTABLE<YS::TRPLAYER>`, 0x1405ca288..0x1405ca948) with their slots, in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r8b\`.
- FUN_140421c40, FUN_1404216e0 and FUN_1404215d0 in `r8a\`; FUN_1403aa370 in `r8c\`; the uses of 0x191/0x19a/0x19b in `r8d*.txt`; FUN_140403be0, FUN_140404410, FUN_1404045e0 and FUN_140404790 in `r8e\`; FUN_1404060e0 in `r8g\`; the button tables in `r8h.txt`.
- Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-right`, `tr-left`, `tr-a`, `tr-b`, `tr-c`.

## What the original does

- TRPLAYER's init sets the command manager to mode 9 (FUN_1403db140(obj, 9)). FUN_1404060e0 case 9 fills the button rows from the table at 0x1405cc4c8 (command, selector): (0x193, 1), (0x192, 3 = Square) and (0x191, 4 = Cross).
- TRPLAYER slot 39 (FUN_140403550) plays each command's motion at once, with no blend:
  - 0x191: 0xb8, or 0xb5 when the command manager's +0xb50 is below zero;
  - 0x192: 0xbc, or 0xbb below zero;
  - 0x193: 0xbd;
  - 0x19a: 0xbe.

  Any other command goes to the common handler FUN_1403aa370.
- The deck itself (slot 57, FUN_140403f10) holds 0x19b, whose row greys out when mission gauge 1 is empty. It holds 0x19c as a reaction while FUN_1403fb870(1) allows it.
- The 0x19b/0x19c handler with motions 0xc9/0xa1 (FUN_140404410 / FUN_140404790) belongs to NMPLAYER's vtable, not TRPLAYER's. tr02's mission plays 0xa1 at its end.
- Commands 0x191..0x19c read from `03system.bin` `cmd`: their names are messages 18727..18732 and 33247 (fields only, no text).

## Changes

- `player::light_cycle`: the rider's command motions, `BUTTON_ROWS` and `command_motion`.
- `Player::tick_cycle`: Cross, Square and Jump play 0x191, 0x192 and 0x193's motions while no start or command motion runs, and the rider goes back to his ride when the motion ends. The lean does not replace a command motion.
- The rider's kit loads the six command motions (`drive_room.rs`).
- On the cycle, Cross is 0x191 itself, not the deck's top row (`room_simulate.rs`).
- Test aids:
  - `KH2RW_CYCLE_ATTACK=<n>` presses Cross every n ticks in an autoplay run;
  - a `cycle_rider` log event gives each rider's place and HP, and Sora's, every 60 ticks.
- `data` bin `command_probe` prints command records' fields.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| tr02 autoplay (`minigame-tr02.json`, `KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left|right KH2RW_CYCLE_ATTACK=8`) | PASS for the commands. Cross plays 0xb8 every press after the start motion (488, 552, 616 … in `tr-a`) and the ride resumes after each. The autoplay's Square and Jump played 0xbc and 0xbd in `tr-right`. |
| Enemy riders | Two M_EX600_LC_ATK riders spawn at ticks 30 and 45 (`area_group_spawn`, point 564). They ride from tick 300, while Sora's start motion holds him to about 560. In `tr-b` Sora reaches their stop at x 25710 near tick 1680. In `tr-c` (same aids) the routes parted: the riders were about 25,000 units away. No swing reached a rider, so no hit and no count change (counts stayed [5,0,0]). |
| The race to the count's 0 and the clear | NOT RUN (not reached) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The command manager's +0xb50 is read as the stick's sideways sign on the cycle, and selector 1 as the Jump button.
- [U] How the riders keep near the player (their path, speed or spawn points). Two runs with the same aids gave different routes.
- [U] 0x19b, the deck's gauge command, and 0x19c, the reaction, have no TRPLAYER handler of their own: they go to FUN_1403aa370, which is not modelled.
- [U] Whether the rider's swing windows hit the riders. Never met in a run.

## Verdict

PASS for the rider's commands; the race's clear stays open.

## Next

#169: the riders' path against Sora's (FUN_140421940, their spawn groups), a run where a swing meets them, and the count reaching 0.

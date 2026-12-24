# T439 — Reaction commands: enemies' deck rows, captures for any enemy, Sora's windows to scripts

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("start making all
reaction commands on enemies first then bosses 1:1 using ghidra"); follows T436. Gate: combat and
HUD (P19/P20 work); no gameplay gate moves. Prerequisites: T436, T211, T317–T322 (boss
framework), T432 (area read-ahead), T435 (kit preloading). Build: local `main` at `7158665` plus
this change, built in a private clone (other threads work in the shared folder); package 0.1.2,
Rust 1.99.0 Windows MSVC, release for the runs. Source: the selected Steam KH2FM build 15194255,
validated at each run; the install was only read. Plain headless Ghidra (`analyzeHeadless`,
read-only project copy), no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`out/x12`..`x17`
decompiles, `out/d9`, `d10` trap-table dumps, `out/ptr1.txt`, `out/refs2.txt`, `refs3.txt`,
`out/op_a1c.txt`, `out/inventory3.txt` with the motion ranges 4/6, `groups.py`, `acts.py`,
`coverage.md`, runs `kit1`, `kit2`, `eh21`, `eh21b`, `probe1`, `sam1`, `tt34`, `lk15`, `mu09`,
`he18`, `eh10`, `hb08x`).

## What the executable does

**Deck rows.** Trap 1:237 (FUN_1404300a0, `command_override_top`) calls FUN_1403b2910 with four
commands and a reference to the script's object: unless a limit runs (+0x6c8 bit 25) it closes
any open list (the stack at mgr+0x9a8) and writes the manager's records 3..6 (mgr+0x9b0 +
n×0x24, as FUN_1403b2660 addresses them) with priority 100 where a record is empty or below 101.
While record 3 holds a command (FUN_1403b27e0), the top deck (FUN_1403f36c0) and the second deck
(FUN_1403f3860) are built from those four records alone (FUN_1403b0f20 each); the L1 shortcut
checks the same (FUN_1403f2470). A row runs as any command: FUN_1403d6fc0 does nothing for a
dispatcher case 0 (command 104, "?"), and the others reach FUN_1403a8b10's default branch on the
target.

Samurai (302 "The End") and B_EX390 (672 "The End") put their command in one random row with
104 in the others, and only while `obj_can_decide_command` holds on Sora and his capture motion
has a range 0x13 or 0x12 (`obj_motion_check_range`); otherwise all four are 104. B_EX150,
B_EX370 and B_EX420 use the same trap.

**Sora's motion as scripts read it.** `obj_motion_check_range(n)` (1:150, FUN_14042d1e0) tests
range kinds 0x10..=0x13 of the object's motion (ctl+0x154), and FUN_1403ba070 takes a record
whose chain equals +0x638 while +0x18c bit 21 holds (range 0x1a). On Sora these are his own
captured clip's ranges.

**The command class.** FUN_1403b6a10 compares record flag bits 10..13 with byte +7 of the
object's entry record (FUN_1403b5c10): 1 for every human Sora entry (P_EX100 and its forms and
costumes). Rapid Blow (370) and Rodeo (368) carry bit 10, so a human Sora is never offered them;
the room already did this.

**Captures.** A capture plays the captor's own motion slot on the victim (FUN_1403c65e0), so any
enemy can move Sora; the room's kit must hold the clip ahead.

## Changes

| Change | Where |
|---|---|
| `command_override_top` fills the script's records 3..6 with the object as target | `test_room/enemy_script.rs` |
| While an enemy holds them, both decks show the four records; a list closes; the L1 shortcut and the Attack shortcut stay off; a picked row runs as a command on the enemy next tick (case 0 does nothing) | `test_room.rs` (menu), `reaction_command.rs` (`enemy_deck`, `deck_pick`) |
| Sora's clips keep ranges 18 and 19 too; `script_ranges`; the host gives the script VM's Sora his range 0x10..=0x13 bits and his range-26 state every tick | `game/player/src/lib.rs`, `test_room.rs`, `game/enemy/src/env.rs`, `world.rs`, `enemy_script.rs`, `enemy_battle.rs`, `summon.rs` |
| Captures for any enemy: the capture table grows (ids kept per object); an area reached later or an enemy summoned in registers its captures, and base Sora's kit is rebuilt with them in the background and swapped in (as a Keyblade change does) | `test_room/boss.rs` (`area_captures`), `drive_room.rs` (`base_kit_changed`, `base_external` behind a lock), `test_room.rs` (system) |
| Camera 3 on execute watches the actor Sora has selected | `reaction_command.rs` |
| The tours press every tick while an enemy's command shows, and put the cursor on the deck row that does something [tour setup] | `enemy_battle_tour.rs`, `test_room.rs` |
| The inventory example lists the motion ranges 4/6 that switch a REACTION group on | `data/examples/reaction_inventory.rs` |

## Runs

| Run | What | Result |
|---|---|---|
| `kit1`, `kit2` (roster, no captures at load) | each summoned enemy registers its captures | `capture_kit` for every new model, the rebuilt kit swapped in 35 ticks later; Dusk's Reversal ran 3 times (capture 241) and Surveillance Robot's Snag once (capture 252) from it |
| `eh21` → `eh21b` (B_EX390 fight) | before / after Sora's ranges reach the script | before: 22 picks, every row "?"; after: "The End" in rows 3 and 2, taken twice, captures 254, 255, 256 follow and command 675 is offered and taken |
| `probe1` (temporary probe, removed) | why Aerial Knocker, Living Bone and Tornado Step offer nothing | the class gate above (370, 368); Tornado Step's slot 203 did not play |
| `tt34`, `lk15` | Twilight Thorn, Groundshaker | their captures are Roxas's rig (0140) and lion Sora's (0200), which Sora's kit cannot hold (T317); Groundshaker's script asks for capture 252 every tick |
| `mu09`, `he18`, `eh10`, `sam1` | Shan Yu, Hydra, Xigbar, four Nobodies | no command reached in the run |
| `hb08x` (area walk) | captures on an area change | three areas entered, none with enemies under the programs the walk took: the area path did not fire (the summoned path did) |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,339 tests |
| `cargo build --locked --release -p main` | PASS (the runs' build) |
| `python tools/progress.py` and its tests | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- A picked deck row runs one tick after the press (the menu decides in Sora's update, the enemy
  is reached from the reaction pass before the next one) [I]. Record priorities are not kept, so
  a `command_override` of 101 or more on records 3..6 does not keep `command_override_top` out
  [I]. The menu decide is not checked against FUN_1403b6950 [U].
- The kit's rebuild swaps in when ready (about 35 ticks in the runs); a capture asked for before
  that finds no clip, as before this change. An area's captures were not seen to load in a run.
  Drive forms still hold no captures [U].
- Only range 0x1a's state and the 0x10..=0x13 bits reach the VM's Sora; +0x18c bit 17 (the
  record's own id in +0x638) is not set from his clip [U].
- Camera 3's target is the actor whose TARGET point the room selected [I: the +0xdc8 record].

## Verdict

PARTIAL. Enemies' deck rows, Sora's motion ranges for scripts, and captures for enemies summoned
in follow the executable; B_EX390's "The End" sequence runs end to end in the room. Roxas's and
lion Sora's captures, the bosses not reached by a tour, and the area-change path seen in a run
are open.

## Next

Bosses still to reach in a run (`coverage.md`): B_CA020/B_CA040, B_EX100 (Roxas), B_EX130,
B_EX140, B_EX150, B_EX170_LAST, B_EX210, B_EX220, B_EX270_SIDECAR, B_EX370, B_EX400, B_EX410,
B_EX420, B_HE100, B_LK120 (lion), B_MU100, B_BB100/110, B_HE020, B_MU120, B_EX110, B_AL020.

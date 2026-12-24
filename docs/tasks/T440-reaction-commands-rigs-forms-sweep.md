# T440 — Reaction commands: captures by rig and in Drive forms, Sora's motion to scripts, grabs, Zexion's menu art

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("start making all
reaction commands on enemies first then bosses 1:1 using ghidra"; "keep going"); follows T436 and
T439. Gate: combat and HUD (P19/P20 work); no gameplay gate moves. Prerequisites: T439, T330
(outfits), T435 (kit preloading). Build: local `main` at `3159760` plus this change, built in a
private clone; package 0.1.2, Rust 1.99.0 Windows MSVC, release for the runs. Source: the
selected Steam KH2FM build 15194255, validated at each run; the install was only read. Plain
headless Ghidra, read-only project copy; no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`out/x18`..`x23`
decompiles, `out/d11`, `d12` trap-table dumps, `out/ptr2.txt`, `actmap.py`, `coverage.md`, runs
`s1`..`s7`, `s2b`, `tt34R`/`tt34R2`, `lk15L`..`lk15L4`, `mu09S`, `he18S`, `eh10S`, `hb34S`,
`bb15S`, `eh20S`, `eh21c`, `kit2`).

## What the executable does

**Which clip a capture plays.** FUN_1403c6cc0 hands the captor's slot to FUN_1403c64a0, which
builds the victim's rig name with `"%03d0"` from his class (FUN_1403b5c10: byte +7 of his entry
record) and FUN_1403c65e0 picks the slot's nested clip of that name (and `…1`, `…2` for his
weapons). Class 1 is every P_EX100 object, Drive forms and costumes included ("0010"); Roxas
(P_EX110) is 14 ("0140", B_EX100's grabs); lion Sora (P_LK100) is 20 ("0200", B_LK120's). It then
writes the captor's slot to the victim's +0x180, so the victim's motion id reads as that slot.

**Command menu art.** Trap 1:359 (FUN_14042c3c0 → FUN_1403daf00) looks up the object's own
`comd` image and sequence (BAR types 0x18 / 0x19 of its archive, `obj/<model>.a.us`) and hands
them to the menu (FUN_14015dde0); 1:360 (FUN_14042c3e0 → FUN_14015db30) puts the menu's own back.
Zexion (B_EX370) does this for his book.

**Grabs.** `obj_attach` on Sora (FUN_1403d9fe0) carries him at the holder's bone; the rewrite's
script world placed every carried object but him.

**Trap 4:0.** Slot 0 of table 4 (0x140757250) is empty: the VM (FUN_14041b400 case 10) calls the
slot's routine without a check, so the original never runs a path that reaches it.

## Changes

| Change | Where |
|---|---|
| Captures are kept by rig; base Sora and his Drive forms take "0010" (forms had none), a worn body its own rig (`capture_rig`, `rig_captures`) | `test_room/boss.rs`, `drive_room.rs` |
| New captures rebuild whichever kit is on screen (forms, worn bodies too) | `drive_room.rs` (`base_kit_changed`) |
| A kit leaves out an external motion made for another skeleton instead of refusing the whole kit | `test_room/character_kit.rs` |
| The script VM's Sora gets his motion id (a capture's is the captor's slot) and whether it has played out, so a grab loop waits on it | `game/enemy/src/env.rs`, `world.rs`, `enemy_script.rs`, `enemy_battle.rs`, `summon.rs`, `game/player/src/lib.rs` (`motion_played_out`) |
| Sora is placed on his holder while a script keeps him attached | `game/enemy/src/world.rs` (`follow_attachments`) |
| `obj_hook_command_image` / `obj_reset_command_image`: the menu wears the object's own `comd` sheet | `enemy_script.rs`, `boss.rs`, `test_room.rs` (`menu_object_skin`, `object_skin`, `menu_sheet`) |
| Tour aids: `KH2RW_TOUR_ACT_SWEEP=<ticks>` starts each script actor's acts in turn (swept enemies are kept up); `KH2RW_TOUR_SLOT` lengthens roster slots; `KH2RW_TOUR_BODY=<model>` wears a body; the roster switches an enemy on once Sora's kit has its captures [tour setup] | `enemy_battle_tour.rs`, `drive_room.rs` (`kit_pending`) |
| `boss_capture` logs the clip and whether the kit holds it | `boss.rs` |

## Runs

| Run | Result |
|---|---|
| Act sweep, ordinary enemies (`s1`..`s7`, 2,400 ticks each, next act every 80) | newly run end to end: Bolt Tower 380 and 663 Bolt Reversal (captures 253, 254), No. 1 668 Ready Go!, Silver Rock 328 Shift Shot (252), Dancer 397 Wild Dance (252); offered but refused (air, mid-attack): Magnum Loader 309, Morning Star 70/71, Assassin 303; Minute Bomb's 311 was taken before its captures reached the kit (the roster now waits) |
| `mu09S`, `he18S` (act sweep) | Shan Yu: 270 Press then 271 Takedown, captures 252, 253, 255, 256; Hydra: 346 Phil One-Two, capture 258 |
| `tt34R2` (Roxas) | Twilight Thorn's grabs 253, 255, 257, 259, 260 play on Roxas |
| `lk15L2` → `lk15L3` (lion Sora) | Groundshaker's grab 252 plays; before the motion-id feed its script recaptured every tick (1,496 times), after it once; `lk15L4`: Sora stays on Groundshaker for the grab; its Leap (495) was not offered |
| `eh21c` | B_EX390 unchanged by the motion-id feed (672 twice, 675) |
| `eh10S`, `hb34S`, `eh20S` | forcing acts out of context faults these bosses' scripts (memory faults, trap 4:0): the sweep is a tour artifact there; their commands, and Zexion's menu art, are not seen in a run |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,339 tests before the attach change; after it clippy again and the enemy crate's 205 tests PASS |
| `cargo build --locked --release -p main` | PASS |
| `python tools/progress.py` and its tests | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- Byte +7 is also read as the weapon joint elsewhere in the rewrite (`ObjectEntry::weapon_joint`);
  the class reading here is FUN_1403b5c10's.
- A carried Sora stands at his holder's origin unless the host knows the bone [I]; the carried
  object's offset and turn (+0x680..+0x68f) are not kept.
- The motion-id feed marks a motion played out from its last frame; the executable's flag is the
  motion controller's own [I].
- Zexion's art: the sheet loads from `obj/<model>.a.us` (this build's language) [I]; not seen in a
  run.
- The act sweep forces acts the scripts would not start then; runs with it show what a state
  offers, not when the original reaches it.

## Verdict

PARTIAL. Captures now follow the victim's rig (Roxas, lion Sora, Drive forms), scripts see Sora's
motion id and end, grabs carry him, and Zexion's menu art is wired; Shan Yu, Hydra, Twilight Thorn
and several more ordinary enemies ran in the room. Groundshaker's Leap, Xigbar, Zexion, the final
Xemnas, Sidecar, B_EX400/B_EX420 and Xaldin's Jump are open.

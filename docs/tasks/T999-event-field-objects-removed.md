# T999 — Cutscenes: a scene that takes the room over has no save points (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T999 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T996 (the room's chests and save points in a scene) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/scene-hide` off local main bb5a2220 |

burba (2026-11-28), on T996: "some scenes hide that stuff and i think most do". T996 read the object loop only and concluded that every room object stays in a scene unless a 0x4D record hides it. That missed what the event's start does to the room.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `d90`–`d95`, `refs-24edc.txt`, `refs-8ee40.txt`, `refs-bf2ac8.txt`, `refs-8ee70.txt` (the draw test FUN_1403ba840 and the two states it asks: the summon entrance and a menu's model slots, neither an event's);
- `refs-171e8.txt`, `refs-bfa40.txt`, `d96` (the object group stop: FUN_1403bf2c0 / FUN_1403bf2e0 / FUN_1403bfa40);
- `refs-bf8f0.txt`, `d97`–`d100` (FUN_1403bf8f0 and what it calls, FUN_14039cca0, FUN_1403b6050, FUN_1403cac50);
- `refs-chestvt.txt`, `vt-chest.txt`, `d101`–`d103` (the chest class's slots, FUN_1403b44a0, FUN_1403b45c0, FUN_14039db20);
- `args-e0460.txt`, `layers.txt` (the layers objects load at);
- earlier decompiles of FUN_1403ac350 / FUN_1403ac750 / FUN_1403ac000 (`research\boss-01\out\e1`) and FUN_1403e0660 (`research\combat-feel-20261017\g\d32`).

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\hide-tt09.out`, `hide-tt09-kept.out`.

## What the exe does

- **An object's class value** (vtable +0x70, the chest's is the base FUN_1403b44a0) is the layer its model file was loaded at (FUN_14039db20 finds the file by name and answers its +0x48). An area's spawn asks for layer −1 (FUN_1403fff10), which FUN_1403e0660 reads from a table by objentry type (1405c8500):

  | objentry type | layer |
  | --- | --- |
  | 18 prize box | 1030 |
  | 10 chest | 1080 |
  | 5, 6 weapons; 8, 13, 23 field objects | 1090 |
  | 11 | 1110 |
  | 7 save point, 20 shop point, 24 puzzle piece | 2100 |
  | 22 | 2200 |
  | 0 player | 2300 |
  | 1 party member | 2400 (2410, 2420 by slot) |
  | 2, 9, 15, 16, 17 townspeople and the like | 2500 |
  | 3, 12 bosses | 2600 |
  | 4, 21 enemies | 2700 |
  | 19 summon | 5000 |
  | 14 | 5100 |

- **An event's start** (FUN_1403ac350) reads its `evtp` row. With flags bit 0 (every mode but 11–15 and 17) the event takes the field over: FUN_1403ac750 state 0 starts the row's fade, state 1 waits for it and calls **FUN_1403bf8f0(2000)**, state 2 calls FUN_14039cca0(2000).
  - FUN_1403bf8f0(2000) first ends the field's passing things (eleven calls: the lock, held objects, the summon, prizes and others, not traced one by one), then walks the object list: an object of class **2000 or more** gets its vtable +0x48, the base's FUN_1403b45c0: its parts are deleted, its script and model are let go and +0x120 gets bit 19, the bit the object loop skips it for (FUN_1403baa80). An object **under 2000** starts its act named `event` when its act table has one (FUN_1403cac50) and, when it hangs on no other object, is put back where it was made (FUN_1403b6050).
  - FUN_14039cca0(2000) retires the files of layer 2000 and up.
  - So a scene that takes the field over has the room's chests and field objects, and none of its save points, shop points, puzzle pieces, townspeople, enemies or party.
- With bit 0 clear the event plays over the running field: nothing is removed; objects of groups 0 and 1 stop updating unless flags bit 3 is set (FUN_1403bf2c0, read by each class's vtable +0x78 through FUN_1403bfa40).
- **0x4D** (FUN_1403bf7a0(2000)) hides the objects **under** 2000 that are not event actors: the chests and field objects. It does not touch a save point. With 32 records in 30 events it is the tool for the scenes where a chest would be in the picture.
- The draw test FUN_1403ba840 hides an object for +0x124 bits 0x180, during a summon's entrance (FUN_1403de250 == 1, unless +0x6c8 has bit 2 or 6) and while a menu holds one of its four model slots (FUN_14038ee40, unless +0x120 has bit 10). None of these is an event's.

## Changes

- `cutscene`: `--field-kept` says the event plays over the running field. Without it the room's save points are dropped (their effects are not read into the scene); the chests stay and 0x4D hides them as before. The `event_room_objects` line reports `field_kept`.
- `story_events`: `start_event` passes `--field-kept` for an entry whose mode does not take the field (`takes_field`). `event_programs` now answers the room's own programs first: the entry's event starts in the room as it is, and the jump is read when the event ends (FUN_1403ac750 state 9).
- T996's record carries a correction note.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| tt09 503 with `--programs 335,0,0` | PASS at the log: `event_room_objects` reports 3 chests, 0 save points, `field_kept` false |
| The same with `--field-kept` | PASS at the log: 3 chests, 1 save point |
| Captures of either run | NOT RUN: both runs stood at frame 0 and timed out with no picture (the window does not draw while the PC's screens are off); T996's `obj-tt09` captures show the save point's light this change removes |
| A room starting an event with `--field-kept` | NOT RUN |
| A chest seen in a scene, an event with a 0x4D record | NOT RUN (as in T996) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The save point's class is taken to end its object through the base's vtable +0x48 as the chest's does; its own class table was not read. Its layer (2100) is from the type table.
- [I] An object's `event` act is not played: a chest has no script; the field objects that have one (type 8, 13, 23) are not drawn in scenes here.
- [I] A file loaded earlier at another layer would keep that layer (FUN_14039db20 answers the loaded file's); not seen for a save point.
- The eleven clean-up calls at the head of FUN_1403bf8f0 are named from their shape only.
- burba's "most do" holds for save points by this trace. For chests the exe keeps them in the scene unless the scene's own 0x4D record hides them; this is not checked against the installed game.

## Verdict

PASS at build and log level; no picture taken.

## Next

- One capture run of tt09 503 when the screens are on, and of an event with a 0x4D record.
- The room's field objects (types 8, 13, 23) in a scene, with their `event` act.
- The programs for a scene played from the Theater.

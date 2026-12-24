# T996 — Cutscenes: the room's chests and save points stand in a scene, and SeqHideObject (0x4D) hides them (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T996 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T989 (the room's hand-over save reaches the event) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-objects` off local main bc2099e7 |

burba (2026-11-28): "do whats not built". 0x4D was decoded and not played: 32 records in 30 events, 29 of them hiding.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `refs-hide.txt`, `d80` (FUN_1403bf7a0, FUN_1403bf9d0, FUN_1402da660);
- `find-124.txt`, `refs-b3180.txt`, `vt-obj.txt`, `find-80.txt`, `find-88.txt`, `d81` (FUN_1403efa60, FUN_1403efd70, FUN_1403d7db0, FUN_1403d4bd0);
- `refs-cc3d0.txt`, `d82` (FUN_1403bf5e0), `d83` (FUN_1403baa80, FUN_1403baad0, FUN_1403bfd30), `find-120.txt`.

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\obj-tt09` (with `--programs 335,0,0`), `obj-tt09-0` (without), `obj-tt09-compare.jpg`.

> **Corrected by [T999](T999-event-field-objects-removed.md):** the conclusion below that a room's objects stay drawn during an event unless a record hides them holds for the chests only. An event that takes the field over removes every object of class 2000 and up as it starts (FUN_1403bf8f0), the save points among them, and 0x4D hides the objects under 2000 (the chests), not a save point.

## What the exe does

- **0x4D (FUN_1402da660):** `show == 0` calls FUN_1403bf7a0(2000): every object of the list `DAT_142a171c8` whose +0x6c8 bit 5 is clear and whose class value (vtable +0x70) is under 2000 gets +0x124 bit 7; otherwise FUN_1403bf9d0(2000) clears it. Only this record calls either.
- **The object loop (FUN_1403bf5e0 -> FUN_1403bfd30):** an object is skipped whole only with +0x120 bits 0x10080000 (FUN_1403baa80). FUN_1403baad0 stops an object's update while FUN_1403de250 answers 1 and its +0x6c8 has neither bit 2 nor bit 6, and the object is still handed to the draw (FUN_1403cc3d0) after it. So a room's objects stay drawn during an event unless a record hides them.
- The class methods at vtable +0x80 / +0x88 that set and clear +0x124 bits 0x300 are the weapons' (their only callers are FUN_1403ef750, FUN_1403efa60, FUN_1403efd70, FUN_1403eff20, FUN_140422fd0), not an event's.
- The ARD's `map` record lists each program's spawn sets: in tt09 the save point, three chests, the skateboard and the player's points.

## Changes

- `area::AreaSource::scene_objects` (`area::SceneObjects`): the area's scripts under given programs (−1: the story table's, with the hand-over save's story state applied), then the chests and the save points with their effect containers. No map, townspeople or enemies are read.
- `cutscene`:
  - `--programs <map>,<btl>,<evt>` reads them; the room passes it when it starts an event (`story_events::event_programs`: the jump's programs when the event is at the jump's place, the room's own when it is here);
  - the chests are spawned as the field spawns them, closed or open by the save's bit; `room_objects` shows or hides them by the last 0x4D record (`room_objects_shown`);
  - a save point's element 1 runs among the map's effects from the start (`fx::OBJECT_GROUP`).
- The session's source is shared with the object loader (one check).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `obj-tt09` (tt09 503 with `--programs 335,0,0`) against `obj-tt09-0` | PASS: `event_room_objects` reports 3 chests and 1 save point; the save point's light stands in the station in three of the six captures and is absent without the programs |
| A chest seen in a capture | NOT RUN (none of the six shots holds one) |
| An event with a 0x4D record | NOT RUN |
| A room starting the event with its own programs | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] How the exe keeps the field's player and members out of an event's picture is not traced; they are not drawn here. Neither are the room's townspeople, puzzle pieces, shop points and enemies, which the exe would keep by the same loop.
- [I] A save point's effect is not hidden by 0x4D here (the record hides objects; whether their effects follow is not traced).
- The Theater and the Cutscenes screen pass no programs, so their scenes have no room objects.
- The frozen state (FUN_1403baad0) needs nothing here: a chest stands still anyway.

## Verdict

PASS at build and run level.

## Next

- The room's townspeople and pieces in a scene, and the party's hiding.
- The programs for a scene played from the Theater.

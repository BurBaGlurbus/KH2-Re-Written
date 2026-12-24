# T1354: Area kind-6 zones and MINIGAME spawn objects (#217)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #217; area spawn points (T700). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | `area::Area::activate`, the zone hits, `test_room/field_npcs` (townsperson pop-in). |
| **Build/source identity** | local main after 6814dcbf; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- FUN_1403fe320 case 5 handles a kind-6 point.
  - Each of the point's spawn-type-2 entities with no living object of its serial (FUN_1403b41e0) is made
    (FUN_1403fe590).
  - A new object (+0x9b8 bit 4 clear) fades in: FUN_1403b7810(+0xa08, 0, 1.0, 10.0).
  - The case returns 1, so the object's other zones are not tested. It leaves the point's +0xe alone.
  - Only zones whose u16 +0x2c is 1 are tested for a kind-6 point.
- FUN_1403ff550 (area activation) makes an entity of objentry type 0x10 only when FUN_140551d20 passes. That needs the
  object not to be 0x61e, and its sub type (+5) to be one of 0, 1, 2, 5, 6, 0xf, 0x10, 0x11, 0x19, 0x1b, 200 or 0xc9.
- FUN_1403ff550 counts the waiting spawn-type-2 entities only for objentry types 4 and 0x15, as `count_waiting` already
  does.

## Census (`data/examples/spawn_point_census.rs`)

- Kind-6 points: 1007 across the installed areas. 61 have a zone with +0x2c = 1, in ca00, hb05, hb10, mu04, mu12,
  tt06, tt07, tt10, tt14 and wi00.
  - Every spawn-type-2 entity on those points is a townsperson (objentry type 15).
  - The rewrite already pops those in and out on the same zones (`zone_spawns`, `field_npcs`, with the same ten-tick
    fade).
  - So the area code has nothing more to make. The zone match now stops at a kind-6 point, as case 5's return of 1
    does, and the comment names where the townspeople are made.
- Type-0x10 entities that FUN_140551d20 passes: 12. They are the Pooh games' players and friends (po06, po07, po08)
  and al14's carpet (spawn type 3).
  - The prizes (sub type 51) and the PO0x_F_ pieces (sub types 20 and 21) stay out, as in the exe.

## What changed

- `area::Area::activate` takes each objentry's type and sub type. A type-0x10 entity goes through `minigame_made`
  (FUN_140551d20) instead of always being skipped.
- `main::area::loading`'s object maps carry the sub type.
- New research example: `spawn_point_census`.

## Runs

- mgpo07 (`minigame-po07.json`) and mgal14 (`minigame-al14.json`), 300 frames each, release build: both rooms loaded
  and ran with no faults.
- The made type-0x10 objects are not fighters (`enemy_battle::supported`), so the area places nothing new for them.
  The games' own code draws their pieces.

## Checks

- `cargo check --workspace --all-targets --locked`: PASS.
- `cargo clippy -p area -p main --lib --bins --no-deps --locked`: no findings in the changed code.
- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- One of these rooms compared with the installed game: NOT RUN.

## Uncertainty

- [U] A kind-6 entity of any type other than 15 would be made by the exe and not by the rewrite. The installed data
  has none.

## Verdict

PASS at build and run level; NOT RUN against the installed game.

## Next

None for the area layer.

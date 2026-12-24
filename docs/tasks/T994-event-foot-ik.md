# T994 — Cutscenes: SeqIk (0x1C) puts the feet on the ground (#177, #164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T994 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T377 (the chain solve), T990 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-rest` off local main 8e53942e |

burba (2026-11-28): "continue". 0x1C was decoded and not played: 158 records in 39 events, 144 of them switching it on (Agrabah, the Pride Lands, Port Royal).

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\`:
- `cutsound-t980\out\refs-foot.txt`, `d60` (FUN_1403c8070, FUN_1401a4510, FUN_1401a4d40, FUN_140163fc0), `d61` (FUN_1401a8670, FUN_1401a8d90, FUN_1403ba940, FUN_1403b4f10, FUN_1401abd10);
- earlier decompiles read again: `byte-match-20261025\ghidra\out-2\` (FUN_1401d3b80, FUN_1401712b0), `issues-20261102\b73\` (FUN_1401c3a30), `enemy-ai-20261016\out\life8\` (FUN_1403c73c0).

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\rest-ik` (on), `rest-ik0` (`KH2RW_NO_FOOT_IK=1`), `rest-ik-compare.jpg`, `rest-ik-feet.png`.

## What the exe does

- **The foot table (FUN_1403c8070, each motion update, FUN_1403c73c0):** built when the controller's +0x168 bit 0 is set, the entity's +0x120 bit 30 is clear, and the object meets the map (FUN_1403ba940) or has +0x6c8 bit 5. One 0x20-byte entry for each object collision entry of kind 10, then of kind 11, whose group is on (FUN_1403b4f10). FUN_1401a8670 writes the parent of the entry's bone (+0x1c), the entry's height as a float (+0x18) with flag 0x80000, and flag 0x100000 for kind 11; FUN_1401a8d90 ends the table (0x200000).
- **SeqIk (FUN_1402d0ed0):** an event object is made with bit 30 set; a record with `on` clears it.
- **In the evaluator (FUN_1401d3b80 / FUN_1401d60f0, before a two-joint chain's solve):** for a chain whose top joint a table entry names, the target goes through the object's matrix into the world; the cast (FUN_1401712b0) runs from the middle joint's length times its scale above it to the entry's height below it, and for a 0x100000 entry a further length and height below; on a hit the entry is flagged, keeps the point, and the target becomes the point the height above the hit, back in the object's space.
- **The cast (FUN_1401712b0 -> FUN_140163fc0, FUN_140173b30):** the map collisions with the polygon filter (0x200, 0x200): only polygons with attribute bit 9; class 0xf.
- P_EX100's entries of kind 10 are on bones 12 and 41 with height 15; P_EX020's on 14 and 23 with height 3.

## Changes

- `collision::World::foot_ray` (filter `FOOT`); `ray_filtered` takes the filter.
- `data::motion_eval`: `Foot`, `Ground`, `evaluate_on_ground`: both chain solves take the placed target. `Skinning::sample_evaluated_on`.
- `cutscene::load::foot_table`: an actor's table from its object collision.
- `cutscene`: `foot_ik_on` (the last 0x1C record), `foot_on_ground` (the cast in the y-down world from the object's scene placement), `actor_placement` (the placement, now made before the pose). `KH2RW_NO_FOOT_IK=1` leaves the feet as the motion has them. The log line `event_feet` counts the feet placed.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p collision -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `rest-ik` (al09 151 to frame 900) | PASS: 562 `event_feet` lines on actors 0..3; both feet on the ground in 490 of them |
| `rest-ik` against `rest-ik0` at frame 150 (`rest-ik-feet.png`) | PASS: Donald's feet, sunk under the mound without it, stand on it; no leg stretched or folded in the five captures |
| The Pride Lands and Port Royal scenes | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] The controller's +0x168 bit 0 is taken as set; its writer is not traced.
- [I] The object's turn at the cast is the script's; the slope's tilt (`slope_tilt`) is applied after the pose.
- Not built: the entry's hit flag and kept point (+0x10, +0), which other routines may read; the cast on object collisions (FUN_140163fc0's list beyond the map); the same placement in a motion switch's blend (FUN_1401c3a30), so a blend lead-in in an event is not placed.
- The crystal's colour differs between the two runs; it is an effect, and not from this change.

## Verdict

PASS at build and run level.

## Next

- The same table in the room: Sora, the members and the townspeople stand under the same gate there (#164's open item); `motion_eval::Ground` is ready for it.

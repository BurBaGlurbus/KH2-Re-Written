# T700 — Enemy script services: the decomp's trap tables against the PC's, walk paths for scripts, the target searcher's TARGET shapes and candidate test, B_EX180's eh23 fault

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, briefed by the coordinator for burba (decomp-guided brief T700). Issues #61, #156, #163.
Gate: development of the enemy script engine in the test room; no final gate is inferred. Prerequisites: T133
(script engine), T299 / T305 / T306 (one object list, fighters), T317-T322 (boss fights, sweeps), T501 (natives
census). Build identity: local `main` `26d78e2b` plus this task's files (committed as `f0c8e6d0`), built from a private export of that
commit (the shared folder held other threads' unfinished edits that do not compile). Source: the selected Steam
KH2FM build (Steam build 15194255), validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a
read-only project copy (`ghidra-kh2-t700`), no MCP. Reading reference only: the zcroker/kh2 PS2 decomp (private
clone); none of its code, addresses or offsets are in the repository.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\decomp-guided-20261114\t700\`
(`t700-notes.md`; decompiles `out\a`..`out\e`; logs `logs\`). Runs: `%USERPROFILE%\kh2-t700-out\`.

## What the executable does

- **The decomp's trap tables.** The decomp keeps the table data of two script trap tables, the path traps (35
  slots) and the party traps (60 slots). Both match the PC's tables 5 and 10 slot for slot in their flag words
  (arguments popped, result pushed): no slot differs. The decomp's hand-given names are off by one slot in several
  places, so only its bodies were read, never its names. The other tables (0, 1, 2, 4, 6, 7, 8) are retail data in
  the decomp, so their order cannot be compared. Of the PC's 828 slots, 682 have a handler; the 146 without one are
  not called by any installed enemy or boss script (T501's census).
- **Walk paths.** An object made from a spawn point keeps that point's unit (+0x9e8, FUN_1403b3080). The route traps
  read the unit's walk paths: FUN_1403ff460 by id (a path's u16 at +0; an id below zero takes the first path; a unit
  with no paths answers nothing), FUN_1403ff4a0 by group (byte +5), FUN_1403fe2d0 a unit by its point's id (header
  u16 at +2), and FUN_1403a5160 / FUN_1403a51c0 the same over a list of units. The room never gave an object its
  unit and never answered the path requests, so `obj_set_path`, `set_path_by_id` and `set_path_by_group` always
  failed.
- **The target searcher** (FUN_14053fb80, FUN_14053ff10):
  - It walks the object list, skips objects held by the leader (+0x6a0's holder with +0x6c8 bit 7), and for kind 0
    wants the enemy class (+0x6c8 bit 4), for kinds 1 and 2 the party class (+0x6c8 bit 2). The port tested Sora's
    bit (+0x6cb bit 0) for kinds 1 and 2.
  - With the searcher's "hide from friend" bit (byte 6 bit 0, trap 10:55) an object with +0x120 bit 15 is skipped.
    The port stored the bit but never read it.
  - Kind 2 and party-class objects are always candidates; others pass FUN_1403ba260: posed once (+0x9b8 bit 10),
    +0x120 bit 5 clear, and a TARGET shape whose group is on.
  - A shape is a TARGET collision entry (kind 3) whose group is on (FUN_1403b4f10), posed by FUN_1403c9c00 (the
    bone's matrix times the entry's offset, raised by its height offset, radius +0x10). The id a target record keeps
    is the entry's group byte. The port had one shape per object at its position.
  - The one-object search (6:11) takes each shape's distance less its radius. The port left the radius out.
- **B_EX180 in eh23 program 81.** That program registers set `b_97` (B_EX170, B_EX340) and no mission; B_EX260, which
  B_EX180's OBJ_INIT searches for (entry 2140), is only in programs 73 and 76 (set `b_99`). B_EX180 itself comes from
  the map set `m_50`, registered by every eh23 map program. Its first act, `battle_start`, waits while an event is
  current (`event_is_exec`), then `mode_battle` starts `idle_wait`, which reads B_EX260's position every tick.
  FUN_14042b7b0 (`obj_pos`) has no guard for an empty reference, so the executable could not run `idle_wait` without
  B_EX260 either. In the game B_EX180 can only get there in 73 and 76, or while an event holds it in `battle_start`.
  The sweep's pairing of map program 0 with battle program 81 and no event is not a state the game was shown to
  reach. Programs 73 and 76 run without a fault.
- **B_EX390** (eh21 program 65): fixed in T317 and clear in the 2026-11-01 boss sweep; it uses the one-object search,
  so it was run again after this change (below).
- **Lights** (not changed): FUN_1403f7040 frees a light whose fade reaches 0 (FUN_1403f7580); colour and fade-in
  (FUN_1403f76e0, FUN_1403f7680) do not put it back on the list, so a freed light never tints again until a new one
  takes its slot. Here a faded-out light only stops tinting and comes back with its next fade-in.
- **Look-at** (not changed): `obj_look_start` / `obj_look_end` keep the object's head look (T133). The 230 routine
  (`_RTN`) scripts that call them are not run by the room, and the three field objects that call them outside
  routines (F_TT140, F_TT150, F_TT160) are not placed as script objects, so no running script needs the head turn.

## Changes

- `test_room::area_units` (new): the area's units in their order, each with its point id and walk paths, the unit
  each spawn serial came from, and the lookups by id, by group, the area-wide one and the unit by point id.
  `area_enemies` sets it when it places an area's spawns; a placed object gets its unit (`Sysobj::unit`), and the
  script host answers `Env::walk_path` and `Env::walk_unit` from it.
- `enemy::sysobj::TargetShape` and `Sysobj::targets`: the object's posed TARGET shapes whose groups are on.
  `enemy_battle` hands each script fighter last tick's pose (`ShapePose::targets`, filtered by its group mask) before
  its script runs.
- `traps::searcher`: the candidate test above (holder, class bits by kind, the hide bit, FUN_1403ba260's flag and
  shape terms), the shapes from `Sysobj::targets` with their group ids, and the radius in the one-object search.
- The script fighters' state log carries the unit, the route's progress and the number of TARGET shapes.

## Checks

| Check | Result |
| --- | --- |
| Decomp tables 5 and 10 against the PC's flag words | PASS: 35 + 60 slots, no difference |
| Unit tests (generated data): `a_units_paths_are_found_by_id_group_or_first`, `the_area_search_takes_the_first_unit_that_answers`, `units_are_found_by_their_points_id`, `a_raw_header_gives_id_flags_and_group`, `the_search_takes_posed_target_shapes_and_their_groups`, `enemies_hidden_by_flag_bit_5_are_no_candidates`, `party_searches_take_the_party_class_and_honour_the_hide_bit`, `the_one_object_search_takes_the_distance_less_the_radius`, and the searcher's earlier tests | PASS |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (36 test binaries, 1796 tests, none failed), `cargo build --locked`, `cargo build --locked --release -p main` (`fmt.txt`, `clippy.txt`, `cargo-test.txt`, `build-debug.txt`, `build-release.txt`) | PASS |
| `python tools/progress.py` and its synthetic tests (10) | PASS |
| `--features main/skate3` checks | NOT RUN: nothing under `skate3` or `source/extras/skateboard` changed |
| Tour eh21 program 65 (B_EX390), 3600 ticks, bosses on, 1 HP at tick 1500 (`after-eh21-btl65`) | PASS: no script fault, the mission's clear at tick 3240 (the 2026-11-01 sweep, an older build, cleared at 2041). Its object has unit 1 and one posed TARGET shape |
| Tour lk02 program 51 (the hyenas, B_LK100_*), same settings (`after-lk02-btl51`) | PASS for what it shows: no fault; all three hyenas have their unit (5) and one posed TARGET shape. Their point has no walk paths (header +8 is 0), so `obj_set_path(-1)` fails as in the game; no route was built. The mission does not clear in 3600 ticks (it did not in the old sweep either) |
| A run in which a script builds a route from a walk path | NOT RUN: neither toured program has one, and no short tour that does was found |
| Comparison with the installed game | NOT RUN |

## Uncertainty

- The area-wide path list (DAT_142a10018): its writer is not traced; it is taken to hold every unit, in order.
- FUN_1403ba260's objentry-type terms (types 0, 1 and 5 never; 8 and 13 not under two global bits) are not kept.
  The leader is taken to be Sora.
- The room's TARGET shapes are last tick's pose (the script runs before this tick's pose is sampled).
- Nothing was compared with the installed game.

## Verdict

PASS for the trace and the change: the two decomp tables match the PC's; the route traps reach the area's walk
paths (unit tests; units handed over in two tours); the searcher's candidate test, shapes and radius follow
FUN_14053fb80 / FUN_14053ff10 / FUN_1403ba260 (unit tests; posed shapes handed over in two tours); B_EX180's fault is
explained, not fixed. A route built from a walk path in a run, lights, look-at and the installed-game comparison are
NOT RUN or not done.

## Next

- Lights: free a faded-out light as FUN_1403f7580 does (world.rs was being changed by T701 at the time).
- Run the routine (`_RTN`) scripts for townspeople, which would need the head look turned on the model.
- B_EX180: play eh23's events in the field so its event-held acts can be seen.

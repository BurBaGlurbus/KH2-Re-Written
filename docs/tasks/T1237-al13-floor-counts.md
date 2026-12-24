# T1237: Agrabah's "Trap" climb (AL13_TRAP) plays through: group enemies join their unit's count when the room loads

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1237 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1236 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 3d99c8be |

## Problem

AL13_TRAP (step 668) is a climb through five floors. Each floor is a
group spawn point (ids 214 to 218, spawn type 2), and each one opens
when Sora reaches its height. The mission script steps on DEAD_GROUP
(signal 3) for each floor and clears on DEAD_ALL (signal 2).

In a run of the step, DEAD_GROUP 214 and DEAD_ALL came together at tick
600. The mission ended after the first floor.

The rewrite counted an enemy into its unit only when the enemy was
made. While the later floors still waited for Sora, every unit's count
was 0. So the first floor's last enemy also raised DEAD_ALL.

The exe counts them earlier. FUN_1403ff550 is the unit's setup when the
room loads. It walks the point's entities. Each ordinary enemy (objentry
type 4 or 0x15) whose serial is not on the room's made list
(FUN_1403f5900) adds one to +0x28 and copies it to +0x24:

- Spawn types 0, 1 and 3 count and are made at once, if the unit is
  enabled.
- Spawn type 2 counts without being made, and this is not gated on the
  unit's enabled bit.

The group maker, FUN_1403fe6f0 (through FUN_1403fe650 / FUN_1403fe590
and the object's vt+0x68, FUN_1403b4bd0), adds nothing. FUN_1403fed40
is the only place that takes one away.

The script's secure-mode calls (1:154 / 1:264, bit 1 of DAT_142a11400)
were checked too. Their readers (FUN_1403abc80, FUN_1403d5310,
FUN_1403d65a0, FUN_1403b6cf0) gate events, damage and commands. None of
them gates the unit signals.

## Change

`source/main/src/test_room/area_enemies.rs`:

- `count_waiting` runs after the room's first placement. Each counted
  type-2 entity that is not listed joins its point's unit, keyed by
  serial.
- `join_unit` skips a serial that is already in a unit, so a group
  enemy is not counted a second time when it is made.

`source/data/examples/ard_sets.rs` also prints each entity's required
count (a research aid).

## Steps

1. Dumped al13's sets: points 214 to 218 with their activators and
   required counts.
2. Decompiled or disassembled:
   - the unit routines: FUN_1403fed40, FUN_1403fed10, FUN_1403ffd90,
     FUN_1403fe320, FUN_1403fe590, FUN_1403fe650, FUN_1403fe6f0,
     FUN_1403feb50, FUN_1403ff510, FUN_1403ff550, FUN_1403ff780 and
     FUN_1403fdce0;
   - the object setup FUN_1403b4bd0 and its vt+0x68 callers;
   - the secure-mode routines: FUN_140430800, FUN_1403aabe0 and the
     DAT_142a11400 bit-1 readers.
3. Searched the exe for writes to +0x24.
4. Ran step 668 under the combat tour, area mode:

       KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=4000 KH2RW_TOUR_DEFEAT=600:200 ... --enemy-combat-tour, step 668, 4000 frames

## Evidence

Private, outside the checkout: `kh2-story-flags-out/runs/a668a`,
`a668c`, `gh/decff4`, `gh/decfe5`, `gh/decfec`, `gh/xsec1`.

- a668a (before): DEAD_GROUP 214 and DEAD_ALL at 600, and the mission
  ended.
- a668c (after):
  - DEAD_GROUP 214, 215, 216, 217 and 218 at 600, 1000, 1400, 2000 and
    2400.
  - DEAD_ALL at 2400, then mission end code 7.
  - Story flag TRAP_CLEAR (7213) at 2542, then the hop to AL13
    entrance 50 with event 153.
- a671a, the free replay AL13_TRAP_FREE (step 671), same aids and
  3000 frames: the five DEAD_GROUPs at the same ticks, then DEAD_ALL and
  mission end code 7 at 2400. The hop to AL13 entrance 51 follows at
  2542. Its mission needed no change of its own.

## Checks

- `cargo clippy -p main -p data --all-targets --locked -- -D warnings` in a clean
  worktree of 3d99c8be plus this change: PASS.
- `rustfmt --check` on the changed files: PASS.
- `cargo test`: NOT RUN.

## Uncertainty

- This changes every room's DEAD_ALL. A room with a group point that
  never opens now holds its DEAD_ALL back, as the exe does. Earlier
  passes were not run again.
- FUN_1403ff550's other terms are not modelled: DAT_142a11428's type
  cap, type 0x10's FUN_140551d20, and the type-1 entrance match.
- FUN_1403ff780 (one entity made later) resets +0x24 to the running
  total +0x28. This is not modelled.
- The tour defeats each floor on a timer. Real fighting is untested.

## Verdict

PASS for the test run. P11 is not advanced.

This commit's code landed inside efe385d2 (the T1252 Gummi commit of
another thread, which shares this checkout's index). The record's
second commit adds the AL13_TRAP_FREE run.

## Next

Agrabah's skipped missions all play through. Next: 100 Acre Wood
(PO06_MS101, PO07_MS201, PO08_MS301).

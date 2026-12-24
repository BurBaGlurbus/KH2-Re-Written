# T1236: Agrabah's "Escort Abu" (AL09_GIMMICK) plays through: the route movement trap 1:178 answers

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1236 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1235 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 32e70931 |

## Problem

AL09_GIMMICK (step 665, ms_gimmick) clears on 130. In a run of the step,
"Go, Abu!" (390) was offered and taken four times. Abu (N_AL090_BTL)
moved from z -7 to z -295 at x 835 and then stopped. His walk path (spawn
point 96) runs from x 824 to x -1039, so he walked sideways.

From N_AL090's script:

- **Command trigger (11).** Command 390 plays 'path_walk'. Command 389
  ("Set the jewel!") raises 130 (1:144, 1:41) and plays 'goal'.
- **path_walk.** For two motion loops, each frame it sets the wish
  direction (1:4) to 1:178's vector.
- **path_move.** Between walks it follows the path (1:177). In zone 73
  (1:145, the kind-4 point holding the object, +0xcf4) it enables
  collision 2. That collision offers 389.

1:178 (FUN_14042d930 -> FUN_1403b86a0) answered a zero vector in the
rewrite, marked [I]. In the exe, with a route (+0x630) it is
FUN_14054f980: FUN_14054f7c0 (`Route::follow_direction`) from the
object's position and its facing (+0x680), looking the route's +0x24 on
with blend 1.0. The vector's w is the route's +0x14. Both route
constructors (FUN_14054e130 for a walk path, FUN_14054e3f0 for an active
path) pass DAT_140623bac (8.0) to FUN_14054df70, which stores it at +0x14.

## Change

- `enemy::route::Route::movement`: FUN_14054f980.
- `traps/route.rs` `movement`: FUN_1403b86a0, a zero vector of w 0
  without a route.
- `traps/gimmick.rs` `path_movement` (1:178) answers it.
- `data/examples/ard_sets.rs` also prints each point's activator shapes
  and walk paths (a research aid).

## Steps

1. Disassembled N_AL090_BTL and F_AL000 and read their act tables. Dumped
   al09's sets with the walk paths and zones.
2. Decompiled or disassembled FUN_14042d930, FUN_1403b86a0, FUN_14054f980,
   FUN_14054f7c0, FUN_14054df70, FUN_14054e130, FUN_14054e3f0,
   FUN_1403b9de0, FUN_1403b56e0, FUN_14042b6f0, FUN_1403ff000,
   FUN_1403ff170 and FUN_1403a4f90.
3. Ran step 665 under the combat tour, area mode:

       KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=3000 KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_TAP_ATTACK=12 ... --enemy-combat-tour, step 665, 3000 frames

## Evidence

Private, outside the checkout: `kh2-story-flags-out/runs/a665a`,
`a665b`, and `gh/decabu*`, `gh/disabu*`.

- a665a (before): four "Go, Abu!" presses. Abu stops at
  (836, -295) and is not offered again.
- a665b (after):
  - Eight "Go, Abu!" presses take Abu from x 835 to x -850 along the
    path, about 220 a walk.
  - "Set the jewel!" (389) is taken at 960. 130 (CLEAR_GIMMICK) at 961.
  - Mission end code 7 with the bonus "Escort Abu to the jewel pedestal".
  - Story flag GIMMICK_CLEAR (7212), then event 152 and 152_END.
  - The area verdict passes.

## Checks

- `cargo clippy -p main -p data -p enemy --all-targets --locked -- -D warnings` in a clean
  worktree of 32e70931 plus this change: PASS.
- `rustfmt --check` on the changed files: PASS.
- `cargo test`: NOT RUN.

## Uncertainty

- F_AL000's ice and wave traps did not strike Abu in the run (no
  'damage_ice' or 'damage_wave'), so the escort's danger is untested.
- The route's +0x14 is read only as 1:178's w. Its other uses were not
  traced.
- The tour presses Attack on a timer. A player's pacing is untested.

## Verdict

PASS for the test run. P11 is not advanced.

## Next

AL13_TRAP and AL13_TRAP_FREE.

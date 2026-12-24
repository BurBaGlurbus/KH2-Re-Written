# T1512: Test aid: the story drive walks room to room to a step's room (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1512 |
| **Gate** | P11 story progression (#221, item 2: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1511; the area scripts' reader used for the read-ahead (`area_objects`) |
| **Build/source identity** | KH2RW from local main at cfbadf9d plus T1511 and this change (test build `binC2`, the run's `binD2`); no exe reading in this task |

## Fault

When the walk's next step is in a room that no exit of this room leads to, the drive warped Sora
there: 71 steps of the walk in run `ung13`, 66 of them inside one world with no programs asked
for. A player walks there through the rooms between.

## Change

- `area/loading.rs`: `AreaSource::area_exits(world, area)` gives the areas a room's open exits
  lead to under the save table's programs for the story state now. It reads the room's scripts
  alone, as `area_objects` does; the two share `scripted_state`. No rule of the game is added.
- `story_drive.rs` (test aid): `route` finds the shortest way to the step's room through the
  world's rooms, this room by its live exits and the others by `area_exits`, and Sora walks into
  the exit toward it (logged `exit` with `via`). At most 8 rooms a step; with no way, or with the
  next exit shut, the warp is as before. A step that asks for programs is still warped to.

## Steps and evidence

Logs are private, outside the checkout. Chain runs with the test room's Shadow kept out:

| Run | From step | Result |
| --- | --- | --- |
| `sx1` | 471 | 473 walked by 1 room between, 478 by 2; 480 walked 1 room, then warped |
| `sx2` | 784 | 790 walked by 2 rooms between; 791 by 1 (run's time ended there); 789 warped (from the ship) |
| `st1`-`sw2` | 471, 505, 784 | two earlier forms (rooms the run had seen) found no way: dropped |

## Checks

| Check | Verdict |
| --- | --- |
| Steps 473, 478, 790 reached by doors and their events fired | PASS (`sx1`, `sx2`) |
| A step with no way still warps | PASS (480, 789) |
| The other same-world warps of the walk | NOT RUN |
| The whole walk on this change | NOT RUN (run `ung18` started on it) |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |

## Uncertainty

- A door the game opens only after the room is come into, or by an event there, is not in the
  map: such a way is not found, and the warp stays.
- A room walked through may fire an entry of its own on the way; the walk then goes on from
  where that leaves Sora. Not met in the two runs.
- Each room on the way costs its load and the drive's idle wait: the unbroken run is longer.
- Warps to another world (23 in `ung13`) are untouched: the world map would be the played way.

## Verdict

PASS at the level of the two short runs; the whole walk on it is NOT RUN.

## Next

The count of warps left when `ung18` ends.

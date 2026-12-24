# T1560: a shape on an object's origin lies ahead of it, not behind

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1560 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T320, T1001, T1527 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 33ea4920 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list13` (step 603, before), `runs/list14/g2/r0` (after); routines in `dec8`; the object's tables in `objs` |

## What was wrong

Step 603 (Space Paranoids, the Dataspace: freeze three computers within two minutes) could not be won.
The command Freeze never lit: at the first computer it was offered 1705 units from the nearest spot Sora
can stand on, and it reaches 1000.

Freeze's shape hangs on the computer's origin, 1000 units along its z axis. T320 marked "forward is +z"
as a guess that had not been compared with the game, and the shape came out behind the computer, outside
the arena.

## What the original does

- FUN_1403b56e0 reads the heading of an attached object from its matrix: `atan2(-m[0x60], -m[0x68])`,
  the third row negated. An object looks along its matrix's -z.
- FUN_1403b7ca0 turns a motion's step by that matrix, or by one it makes itself from the heading plus pi.
  So the matrix is the heading plus pi.
- The room's three computers say the same: with -z ahead the three centres fall on one circle inside the
  arena, a third of a turn apart. With +z ahead they lie outside its walls.

## Change

- `enemy_combat::origin_offset` and `mesh_matrix` give an origin shape's offset as (x, -y, -z) of the
  heading's frame. It was (-x, -y, z). Attacks, commands, targets, bodies and carried collision on the
  origin all go through these two.
- `enemy_script.rs`: the matrix a script gets for Sora's own origin turns the same way.

## Checks

| Check | Result |
| --- | --- |
| Step 603 played again with this and T1561 | PASS: won on the first try, in 6327 ticks. Freeze was offered and taken at the computers. The two changes were not played apart |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no findings in them) |
| Covering unit test | NOT RUN: neither kept test covers shapes |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Every enemy with a shape set off from its origin is affected: its blow or command now lies on the other
  side. The steps won before with such enemies were not all played again.

## Verdict

PASS at run level for step 603. Play by hand NOT RUN.

## Next task

T1561, then on through the list (T1527).

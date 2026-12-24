# T1561: a script is told how its object came into the room

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1561 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1527, T1560 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after T1560 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list14/g2/r0` (step 603); routines in `dec8`; the computer's script listing in `lst` |

## What was wrong

`trap_obj_get_appear_way` (1:110) answered 2 for every enemy. About 520 enemy scripts ask it when they
start.

## What the original does

- FUN_1403b50d0 gives the spawn record's type byte (+0x1c), or -1 where the object has no record.
- The shared start of the scripts reads it. With 2 or -1 the object turns to Sora and plays its
  appearing motion. With 0, 1 or 3 it already stands there, somewhere in its idle motion, facing the way
  the record has it.
- In step 603 the computers of the Dataspace turned to Sora, and the command spots on them with them.

## Change

- `enemy_script.rs`: `Carried::appear` takes the record's type to the object, which answers with it.
- `area_enemies.rs` fills it for what a room places and for what stands on from another player's game.
- [Rewrite] Without a record the answer stays 2, not -1. Both lead to the same branch in the shared
  start; no script was searched for one that tells them apart.

## Checks

| Check | Result |
| --- | --- |
| Step 603 played again with T1560 and this | PASS: won on the first try, in 6327 ticks, three computers frozen. The two changes were not played apart |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no findings in them) |
| Covering unit test | NOT RUN: neither kept test covers scripts |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Objects of type 0, 1 or 3 in other rooms now stand there instead of appearing. The steps won before
  with such objects were not all played again.

## Verdict

PASS at run level for step 603. Play by hand NOT RUN.

## Next task

On through the list (T1527).

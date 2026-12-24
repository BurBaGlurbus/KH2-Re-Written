# T1538: A spawn group makes again what it must after it dies (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1538 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it), T1536, T1537 |
| **Build/source identity** | local main at e852b1bb plus T1536, T1537 and this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | built and played in the one fight that shows it |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra8` (before), `runs/hydra9` (after); the room's spawn points in `room`; the routines in `dec6` |

## Fault

With T1536 and T1537 in, the Hydra of Olympus Coliseum (step 291) could be stunned, its heads cut and
"Phil One-Two" used. The second use stopped the Hydra for good: its script looks for the pot Sora
strikes (object 801), found none, and faulted. The first use had broken the pot, and no other came.

## What the original does

The pot is the one entity of a spawn group whose zone has no edges, and its required count is 100. A
made object goes on the room's made list, and its group does not make it again while it is there.
`FUN_1403ffd90` runs as each object of a group goes:

- one that did not die (+0x9b8 bit 2) comes off the list;
- one that died stays on it, unless its required count is 100 or more: then it comes off, and the
  group makes it again;
- the group then waits the delay in its point's header (+0x20).

The rewrite did this only when Sora left the room.

## Change

- `source/main/src/test_room/area_enemies.rs`: the rule runs as each object goes.
- `Brain::died`: a scripted object that left is no longer counted among the dead the list keeps.

## Checks

| Check | Result |
| --- | --- |
| The routine and the two that make a group (`FUN_1403fe6f0`, `FUN_1403feb50`), read whole | PASS |
| A new pot after each "Phil One-Two" | PASS: the pot came back every time (52 in one run) and the Hydra no longer froze |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (both; clippy's warnings are older code's) |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Uncertainty

- The count of enemies still out (`FUN_1403fed40`) also looks at how an object that left went; that
  is as it was.

## Verdict

PASS for the change. Not compared by hand beside the original.

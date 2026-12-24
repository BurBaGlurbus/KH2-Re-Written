# T1541: A boss made by a script fights as itself (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1541 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it), T1536 to T1539 (the fight up to there) |
| **Build/source identity** | local main at e852b1bb plus T1536 to T1539 and this change; the supported Steam KH2 Final Mix exe and its scripts for the reading |
| **State** | built, and played in the fight that shows it, which is now won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra14` and `runs/hydra15` step 291 (before), `runs/hydra16` and later (after); the listings of the Hydra's and its necks' scripts; `parts.py` |

## Fault

The Hydra in Olympus Coliseum (step 291) could not be beaten. Its HP stopped at 368 of 462 and stayed
there, whatever Sora did.

The stop itself is right. The Hydra's script sets the least HP it can fall to (eight tenths) at its
start. At that point its head can be cut. The script then makes three necks (object 922, B_HE110),
each with HP and a head to cut of its own, and lies down until all three are cut. Only then does it
set the least HP to 1. Phil One-Two is there to stun the necks for 1000 frames.

In the rewrite the three necks were made and ran their script (71 HP each, and they took the stun), but
they were not drawn, had no hit shapes and offered no command.

## What the original does

`trap_sysobj_appear` makes an object like any other: it is on the one object list, with its model,
collision and commands.

The rewrite makes a fighter of its own out of a made object when its motions are read, which was done
for ordinary enemies and friends (types 4, 19 and 21) only. Types 3 (boss parts) play their motions in
their maker's world (T447). A boss (type 12) got neither, unless one of its entry stood in the room
already.

## Change

- `test_room/summon.rs` (`Spawner`): a made boss with a script of its own becomes a fighter.

Four bosses are made by scripts. B_EX180 and B_EX330 are made by one of themselves, so they were
fighters already. B_EX200 has no script and no collision: a hidden body the Twilight Thorn moves, and
it stays with its maker. That leaves the Hydra's necks.

## Checks

| Check | Result |
| --- | --- |
| The Hydra's script from its first cut to its third phase, and the necks' | PASS, read whole |
| The necks in the script's world, before | seen in play: three, 71 HP, no hit shapes, not fighters |
| The necks as fighters, after | PASS: three fighters, struck down to 1 HP and cut with command 238 |
| The fight | PASS: won in 22,438 ticks with 21 of 40 HP left (`runs/hydra20`), all of T1536 to T1539 and T1541 to T1543 in |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (both; clippy's warnings are older code's) |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Uncertainty

- Made objects of type 3 are still not drawn by the room when their maker shows them (T447).

## Verdict

PASS for the change. Not compared by hand beside the original.

# T1542: A shout is heard after its shouter has gone (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1542 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1541 (the Hydra's necks fight as themselves) |
| **Build/source identity** | local main at e852b1bb plus T1536 to T1541 and this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | built, and played in the fight that shows it, which is now won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra16` step 291 (before), `runs/hydra17` and later (after); the routines in `dec6`; the listings of the Hydra's and its necks' scripts |

## Fault

With T1541 the Hydra's necks could be cut, and nothing came of it: nine were cut in one run, each grew
back, and the Hydra never went on to its third phase.

A neck that is cut shouts `neck_dead_reaction`, hides and leaves, all in one frame. The Hydra counts
those shouts, and at three it gets up. It never heard one.

## What the original does

`FUN_1403cacd0` puts a shout in a queue of 64. Once a frame `FUN_1403c9d40` hands each on to every
object of the list. It asks nothing of the shouter, which may have left by then.

In the rewrite each fighter's shouts are passed to the others after all have ticked. A fighter that
had left by then was skipped, and its shouts with it.

## Change

- `test_room/enemy_battle.rs` (`pass_shouts`): the shouts of a fighter that has left are passed on too.

A rough search of the scripts finds 13 other places that shout and leave with no wait between (among
them B_EX210 and M_EX900). Whether any of them showed this fault is not known.

## Checks

| Check | Result |
| --- | --- |
| The two routines above, and the necks' and the Hydra's side of the shout | PASS, read whole |
| Necks cut and heard of by the Hydra, before | 0 of 9 |
| The same, after | 14 of 14 in `runs/hydra17`; in `runs/hydra20` all three, and the last phase began |
| The fight | PASS: won in 22,438 ticks with 21 of 40 HP left (`runs/hydra20`), all of T1536 to T1539 and T1541 to T1543 in |
| `rustfmt --check` and `cargo clippy` on the touched file | PASS (both; clippy's warnings are older code's) |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Verdict

PASS for the change. Not compared by hand beside the original.

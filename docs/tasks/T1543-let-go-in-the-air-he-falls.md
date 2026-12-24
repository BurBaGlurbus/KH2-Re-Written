# T1543: let go in the air, Sora falls

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1543 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1539, T1542 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after e852b1bb |
| **State** | built, and played in the fight that shows it, which is now won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra19` step 291 (before), `runs/hydra20` (after); the routines in `dec7`; the listing of the Hydra's script |

## What was wrong

In the Hydra's last phase command 335 puts Sora on Pegasus. The ride ends with a captured motion of
its own (slot 257), after which the script lets Sora go and waits until he no longer plays it. In
the rewrite he hung at y 136, over a floor at 0, in the last frame of that motion for good, so the
script waited for good too, and the fight could not go on.

## What the original does

- Letting go (1:102, FUN_1403da250) takes him back to the physics mode he had when he was picked
  up. It starts no motion.
- The end of the script's thread on him (FUN_1403d7280, FUN_1403d6f80) starts none either, and no
  motion is queued behind a captured one (FUN_1403c6cc0 clears the queue).
- The ground mode's step (FUN_1403b89a0, FUN_1403b9090) runs every tick, whether he moves or not,
  except while something carries him. Its test of the floor makes a body over nothing leave the
  ground: he falls, and lands. The fall's motion takes the captured one's place, which clears the
  bit the script waits for (1:101).

## Change

The rewrite solves a body that stands still only for a few reasons (a ride, a push, a hover that
ended). The tick after he is no longer carried is now one of them (`controller/tick.rs`).

## Checks

| Check | Result |
| --- | --- |
| Sora after the ride, before | y 136 in the captured motion from tick 10931 to the stop, over 9,000 ticks |
| The same, after | PASS: he falls, lands and fights on after each of 4 rides |
| The fight | PASS: won in 22,438 ticks with 21 of 40 HP left (`runs/hydra20`), all of T1536 to T1539 and T1541 to T1543 in |
| `rustfmt --check` and `cargo clippy` on the touched file | PASS (both; clippy's warnings are older code's) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

A ride (`ride_held`: the carpet, the light cycle) has its own ending in the rewrite and is not
changed here.

## Verdict

PASS for the change. Not compared by hand beside the original.

## Next task

Demyx again (step 282), then the list from step 296.

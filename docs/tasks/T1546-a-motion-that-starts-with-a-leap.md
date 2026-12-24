# T1546: a leap at the start of a motion happens at once

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1546 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1541, T1543 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built, and seen in the fight that shows it |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boat3`, `runs/boat4` (step 389); routines in `dec8`; listings of F_WI400 to F_WI420 |

## What was wrong

Pete's drum shouted for the next prop every 90 ticks and never came down. Its script starts a
motion whose first frame leaves the ground, then asks in the same tick whether it is in the air. The
rewrite left the ground one tick later, so the script read "on the ground", took the hop as over and
started it again, for good.

## What the original does

Starting a motion plays the triggers of its start frame at once (FUN_1403c8a40, FUN_14040e960,
FUN_14040dd70): the take-off (FUN_1403b4da0) is done before the script's next instruction.

## Change

The routines that start a motion for a script (`motion_start`, `motion_change`, the jumps and the
hop) do the take-off of its first frame at once (`take_off_at_start`).

## Checks

| Check | Result |
| --- | --- |
| Before (`boat3`) | The drum hops in place for good; the next prop waits for its shout |
| After (`boat4` to `boat6`) | PASS: each prop flies, lands and leaves, and the next follows |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no warning in the changed code) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

Only the take-off is done at the start. The other triggers of a first frame (sounds, effects) still
come with the tick, which no script can tell apart.

## Verdict

PASS for the change. Not compared by hand beside the original.

## Next task

T1547.

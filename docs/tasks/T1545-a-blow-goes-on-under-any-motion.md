# T1545: a throw goes on whatever motion plays

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1545 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1547 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built, and seen in the fight that shows it; the fight is won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boat2` and step 392 of the runs before it; listing of N_EX760_BTL_WILLY |

## What was wrong

In his second fight (step 392) Pete stood in his shell for good, in the air, and could not be hurt.
He had been hit again while a blow threw him: the flinch took the thrown motion's place, and the
rewrite only stepped the flight while that motion played. The flight never ended, and a fighter in
flight runs no act that waits for the ground.

## What the original does

The flight is a physics mode (4), apart from the motion (FUN_1403b9090 solves its step like any
mode's). Another motion does not stop it; it ends on a floor, or when another mode takes its place.

## Change

The flight is stepped every tick while there is one, whatever plays, and a jump, a fall and leaving
the air modes end it (`sysobj/air.rs`, `sysobj/frame.rs`).

## Checks

| Check | Result |
| --- | --- |
| After, step 392 (`runs/boatC`, `runs/peteB`) | PASS for the change: Pete leaves his shell each time and fights on, 783 HP down to 133 |
| Step 392 won | PASS after T1552 to T1554 (`runs/platB`): first try, 11742 ticks. FAIL before: `boatC` ran out of time with Pete at 156 HP; in `peteB` he and Sora fell through the lift of the fourth scene, whose floor never came (T1552) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no warning in the changed code) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

Landing under another motion than the thrown one goes as any landing does; the original's choice of
motion there is not traced.

## Verdict

PASS for the change, and the fight is won. Not compared by hand beside the original.

## Next task

The list from step 411.

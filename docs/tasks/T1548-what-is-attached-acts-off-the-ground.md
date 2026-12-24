# T1548: what is attached to another acts off the ground too

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1548 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1547 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built; the fight that shows it is won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boat6` (before), `runs/boat7` (after), step 389; routines in `dec8`; listing of F_WI390 |

## What was wrong

Knocked down to his last HP, Pete lies stunned, and his boat's crane is to swing out over the bank so
that Sora can reach what he stole. It never moved, so time ran out with nothing left to do. The
crane had not run one act since the fight began.

## What the original does

An act's first run waits until its object stands on the ground (FUN_1403ca550, FUN_1403ba9a0), except
for one that is attached to another (+0x6a0, FUN_1403da520): it hangs where its holder has it. The
crane is attached to the boat, with gravity off.

## Change

The wait asks whether the object is attached first (`object.rs`, `tick_acts`).

## Checks

| Check | Result |
| --- | --- |
| Before (`boat6`) | `roll_crane` waits at its first instruction from tick 2661 to the end |
| After (`boat7`) | PASS: the crane swings out at tick 2661 and offers its command |
| Step 389 won | PASS with T1549, T1551 and T1553 (`runs/boatF`, first try, 45 of 45 HP) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no warning in the changed code) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

None known.

## Verdict

PASS for the change. Not compared by hand beside the original.

## Next task

The list from step 392.

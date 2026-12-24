# T1550: a command on the menu waits for its window

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1550 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1547, T1548 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built; the fight that shows it is won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boatB` (before), `runs/boatC` (after), step 389; routines in `dec8`; the command table; motions 253 to 256 of F_WI390 |

## What was wrong

An enemy's script can put its own command on Sora's menu, as the crane of Pete's boat puts Hit in the
place of Attack. The rewrite ran such a command at every press. Hit starts Sora's next swing on the
crane, and its blow falls some 10 to 26 frames into the motion, so pressing quickly started swing
after swing and none of them landed.

## What the original does

- FUN_1403b21d0 runs a row of the menu only when its colour is below 4 and the manager's call at
  +0x20 agrees.
- That call is FUN_1403b1e90. It asks FUN_1403b6950, which is what a reaction command goes through:
  whether the motion Sora plays lets the command in now.
- Hit's record names state 274, which the hanging motion has from its start and the first two swings
  from frame 26 and frame 21. The third has none, so it plays to its end.

## Change

A row picked from an enemy's records or deck goes through `rc::usable`, as a reaction command does
(`reaction_command.rs`). The run log says whether it was taken.

## Checks

| Check | Result |
| --- | --- |
| Before (`boatB`) | every press is taken, a new swing every 10 ticks |
| After (`boatC`) | PASS: the swings follow each other after 36 and 30 ticks and the third plays out |
| Step 389 won | PASS with T1549, T1551 and T1553 (`runs/boatF`, first try, 45 of 45 HP) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no warning in the changed code) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

A row of another object's deck (Riku's in the last fight) goes through the same routine in the
original; whose motion counts there is not traced, and it is left as it was. Other fights whose
commands go through this (the cards and dice, the deck of the last fight) were not run again.

## Verdict

PASS for the change. Not compared by hand beside the original.

## Next task

T1551: a motion that turns its root turns the object.

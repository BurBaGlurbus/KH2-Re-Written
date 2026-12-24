# T1565: Sora held by one enemy is held for all of them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1565 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1527, T1564 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after T1564 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list17/g1/r30` (step 752 before), `runs/list21/g1/r0` (after); `dec10`; the listing of the Bolt Towers' script in `lst` |

## What was wrong

In step 752 the lasers of three Bolt Towers caught Sora one after the other (ticks 2113, 2141 and 2166).
Only the last one's hold ran to its end. The other two stood in `atk_laser_hit`, which has no end of its
own, for the rest of the fight, high up and out of reach.

## What the original does

- The script that catches Sora sets bit 8 of his flags (+0x120), "cannot be damaged" (FUN_1403d3570,
  FUN_1403d65a0).
- The towers' script asks `obj_is_star` (1:225, FUN_1403a8ec0) before it catches him, and a laser that
  meets him while the bit is set does nothing.
- There is one Sora, so all scripts see the bit. Here each script has its own stand-in of him, and the bit
  stayed in the one that set it.

## Change

- `world.rs`, `traps/object.rs`, `traps/state.rs`: the bit is kept once for the room, and `obj_is_star`
  answers with it.
- `enemy_battle_hits.rs`: with the bit set a blow does Sora no damage.
- [Rewrite] Each tick the bit is made anew from the scripts that hold it. A script that goes away in the
  middle of its hold can't leave Sora unhurt for good.

## Checks

| Check | Result |
| --- | --- |
| Step 752 | PASS: won on the first try in 9,070 ticks. Three lasers caught Sora, and each tower came out of its hold |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no findings in them) |
| Covering unit test | NOT RUN: neither kept test covers scripts |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Other bosses set the bit during their reaction commands. Sora is unhurt there now, as in the original;
  those fights were not all played again.

## Verdict

PASS at run level for step 752. Play by hand NOT RUN.

## Next task

On through the list (T1527).

# T1564: what a script throws strikes the others too

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1564 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1562, T1563 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after T1563 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list18/g1/r0` (step 739 before), `runs/list20/g1/r0` (after); the listing of Hercules' script in `lst` |

## What was wrong

An attack a script places (`attack_new`) was tested against Sora and the members only. The one exception
was the wrapping gun of Halloween Town. The ball Sora sends off in step 739 (ATKP 1189, Hercules') flew
through Hades.

## What the original does

- One pass tests every attack against every body whose team its mask holds (FUN_1403d0ac0, FUN_1403d2060),
  whoever placed it.
- FUN_1403d1730: the attack is marked as having struck, its hit callback runs with the struck object, then
  its owner's OBJ_ATTACK. Hercules' ball ends on that mark.

## Change

- `enemy_battle_hits.rs`: `script_attack_volumes` (it was the gun's alone) brings the placed attacks of
  every actor to the others of the teams in their mask, with their maker's numbers.
- `enemy_script.rs`: the callback and OBJ_ATTACK get the struck object and the attack.

## Checks

| Check | Result |
| --- | --- |
| Step 739 | PASS for the ball: it strikes Hades for 26 and he can be hurt for some seconds after. He went from 1230 HP to 538 in 24,661 ticks. The run was stopped there for a better test player; whether the fight was won stands in T1527 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no findings in them) |
| Covering unit test | NOT RUN: neither kept test covers hits |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Enemies' thrown attacks now strike the allies and the things of a room (team 3) as well.
- Not built: such attacks striking the objects another script made.

## Verdict

PASS at run level for the ball of step 739. Play by hand NOT RUN.

## Next task

T1565.

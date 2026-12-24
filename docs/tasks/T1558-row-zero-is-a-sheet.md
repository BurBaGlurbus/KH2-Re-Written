# T1558: battle row 0 is a row like any other, so Silver Rocks can be hurt

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1558 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1391, T1527 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after d28fca2a |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list9b` (step 491, before), `runs/list10` (after); the script listing in `lst`; routines in `dec8` |

## What was wrong

In step 491 (Agrabah, seven Silver Rocks at a time, all of them to be beaten) no blow, spell or limit
did any damage: 2375 hits in 30000 ticks, each for 0, and nobody died. The fight could not be won.

T1391 gave objects without a battle sheet no damage, as the original does, but told "no sheet" by the
sheet's number being 0. The Silver Rock's script binds sheet 0.

## What the original does

- FUN_140411350 (`btlobj_set_sheet`) makes a sheet for whatever number it is given and keeps its
  address in the object. FUN_1403d3ba0 gives no damage only where there is no address.
- FUN_1403ebf30 looks the number up in the enemy table and takes row 69 where it is missing. Row 0 is
  there: half the level's HP, and its own weaknesses.
- FUN_1404112b0, the copy (`dup`), does the same with a sheet of the object's own.

## Change

- `Sysobj::sheet` is none until a script binds one; the number 0 counts as bound
  (`damage.rs`, `sysobj.rs`, `traps/target.rs`, `traps/query.rs`, `enemy_script.rs`).
- `enemy_battle.rs` also reads the EXP, prize and strength of row 0 for whoever binds it. It kept
  those of the stand-in, row 69.

## Checks

| Check | Result |
| --- | --- |
| Step 491 played again | PASS: won on the first try, in 4531 ticks (`runs/list10`). The hits that still did 0 are Fire on the Fiery Globes of the later waves |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (`cargo clippy` for `enemy`, `player` and `main`, no findings) |
| Covering unit test | NOT RUN: neither kept test covers damage |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Only the Silver Rock was seen to bind row 0. Other scripts take the number from a table of their own
  and were not searched for it.

## Verdict

PASS at run level for step 491. Play by hand NOT RUN.

## Next task

On through the list (T1527).

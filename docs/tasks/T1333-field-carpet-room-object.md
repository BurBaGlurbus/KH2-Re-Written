# T1333: The field carpet is an object of the room the bosses' scripts can find and grab

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (Jafar, B_AL020; the Jafar clone N_AL070_BTL also calls 6:62). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1327 (the placed carpet kept under Sora by mode 0x13). |
| **Build/source identity** | local main after 616d816b; installed Steam KH2FM PC exe. |

## What the executable does

- `N_AL010_BTL` (objentry 0x168, type 9, part id 0x1390) is an object like any other (FUN_140406940, called from the
  object factory FUN_1403df930). It has no object script and no collision table.
- Jafar's capture (B_AL020, L3114) finds it with `obj_search_by_entry` 360, carries it with `obj_attach` (bone 16386,
  physics mode 3), plays its motions 151 and 152, and on the capture's end (hook L3360) detaches it, starts its motion 0
  and calls 6:62, which puts it back in mode 0x13 (T1327).

## Before

The test room refused the carpet a battle ("combat collision entry absent or ambiguous", then "the model has no object
script"), so it was a still gallery actor: not in the scripts' object list, so 360 found nothing and the grab could not
move it.

## Changes [Rewrite]

- `enemy_battle::supported` and the collision check in `enemy_combat` let the carpet take part with no collision
  shapes (`carpet_room::is_field_carpet`).
- `enemy_script`: an object the game runs without a program gets an empty one (`no_program`: its name, no work, no
  triggers), so it stands in the object list and runs nothing.
- `carpet_room::present`: while no grab carries it (`ScriptBrain::attached`), the carpet object itself takes the mode
  0x13 place and turn; under a grab the attach places it. The drawn actor follows the object.

## Runs

| Run | Result |
|---|---|
| `jf5` (al05 program 62, 3600 ticks, `--enemy-combat-tour`) | The carpet is armed (`enemy_battle_enabled` for both actors), stays under Sora riding in its motion 0, takes no lock-on (only Jafar is targeted, as in `jf4`), no fault. Jafar's acts as in `jf4`. |
| `jf6` (`KH2RW_TOUR_ACT_SWEEP=150`, Jafar only) | Every act of Jafar's ran with the carpet in the list; no fault. None is the capture. |
| `jf7` (`KH2RW_TOUR_KEEP=250`) | No reaction was offered, so no capture. |

## Checks

- cargo build --release -p main --locked: PASS. rustfmt --check on the changed files: PASS. cargo clippy -p main
  --no-deps -- -D warnings: no finding in the changed files (three in files this change does not touch).
- Jafar's grab carrying the carpet and 6:62 after it: NOT RUN (the tours never reach the capture).
- Compared with the installed game: NOT RUN.

## Uncertainty

- [Rewrite] The empty program stands in for "no AI"; the carpet's class update beyond mode 0x13 (its landing call,
  vtable +0x80) is not modelled.
- While carried, nothing turns the carpet's mode 0x13 off but the attach itself; the class's own mode changes are not
  traced further.

## Verdict

PASS at run level for the carpet as an object of the room; the grab NOT RUN.

## Next

A person playing the Jafar fight to the capture: the carpet should be lifted with the capture's motions and come back
under Sora when it ends.

# T1355: `trap_obj_set_random_pos` (#210)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #210; enemy and mission script services (T1351). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | `traps::random_position` (1:247, 1:248), `traps::state` 1:148. |
| **Build/source identity** | local main after 578f49a1; installed Steam KH2FM PC exe. |

## What the executable does

- 1:199 FUN_14042d9c0 takes `(object, centre, far, height)`.
  - It zeroes the centre's NaN lanes in place.
  - FUN_1403fe130 then picks a place by the object's objentry (FUN_1403b5770 → FUN_1403dfeb0):
    - With +0x48 bit 3 (flying), FUN_1403f4080(centre, near 0, far, low −height, high +height, class 2).
    - Otherwise, FUN_1403f3fa0(centre, near 0, far, class 1).
    - The arguments were read from the disassembly, since the decompile hides the scalar ones.
  - FUN_1403b64d0 then places the object there.
- `trap_census` lists one caller: `f_he110_control`.

## What changed

`enemy::traps::random_position::obj_set_random_pos` uses `ground_point` and `air_point`, then places the object as
1:148 does.

## Checks

- `cargo clippy -p enemy --lib --no-deps --locked`: no findings.
- A run of the Olympus object that calls it: NOT RUN.

## Verdict

PASS at build level; NOT RUN in game.

## Next

#210's other called services: 1:226, 1:325, 1:45 and 1:321.

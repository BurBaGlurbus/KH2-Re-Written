# T1563: the allies of a battle are on Sora's side

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1563 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1562 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after T1562 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list17/g1/r27` (before), `runs/list18/g1/r0` (after); the constructors in `dec10` |

## What was wrong

Every battle object made from a script was on the enemies' team. Sora, Donald and Goofy hurt Hercules in
step 739 (17 to 50 at a blow).

## What the original does

- FUN_1403df930 picks the class by the object entry's type, and the class's constructor sets the team
  (+0x4dc): type 9 is team 1, Sora's own (FUN_140406940); types 3, 4, 12, 21 and 23 are team 2
  (FUN_140411700), but not characters 0x417 to 0x423; types 2, 5, 6, 8, 11, 13 and 14 are team 3
  (FUN_140419640, FUN_14041a210).
- An attack's mask leaves out team 0 and its owner's (FUN_1403cf830), and it strikes who is in the mask
  (FUN_1403d2060), except for the healing types 5 and 6.
- Type 9 are the allies: Hercules, Leon, Tron, and the toys of Lock, Shock and Barrel.

## Change

- `enemy_script.rs`: an object's team follows its type.
- `enemy_battle_hits.rs`: every volume asks for the struck object's team, and an ally's motion windows do
  not reach Sora.

## Checks

| Check | Result |
| --- | --- |
| Step 739: no blow of Sora's or the members' hurts Hercules | PASS: none in 19,500 ticks |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no findings in them) |
| Covering unit test | NOT RUN: neither kept test covers hits |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Types 10, 15 to 20, 22 and 24 have other classes, which were not read. They keep the team they had.

## Verdict

PASS at run level for step 739. Play by hand NOT RUN.

## Next task

T1564.

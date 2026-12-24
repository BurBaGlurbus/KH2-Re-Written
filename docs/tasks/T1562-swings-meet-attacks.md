# T1562: Sora's swings meet the attacks of others

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1562 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T069 (guard), T1527 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 530b424d |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list17/g1/r27` (step 739 before), `runs/list18/g1/r0` (after); routines in `dec10`; the listing of Hercules' script in `lst` |

## What was wrong

Only Sora's Guard could turn an enemy's attack. His swings passed through it, and an attack that is
itself a guard (ATKP types 2 and 3) struck him for 0 damage again and again. In step 739 Hades takes no
damage until Sora's Aura Sphere swing (ATKP 1156) has met the ball Hercules holds up (1155, type 2). It
never did.

## What the original does

- FUN_1403d08e0 runs before the attacks are tested against bodies. It tests each new attack against every
  attack of another team: the types must be allowed to meet (DAT_1405c5e98: 0-0, 0-2, 0-3, 1-3), neither may
  stand in the other's record or in its owner's, the shapes must touch and both cones must pass.
- FUN_1403d2140 then runs for both sides: the record, the reflected flag (not for an attack with
  RefactSelf 2) and the reflect callback of the script, which is given the other attack.
- FUN_1403d0ac0: an attack of type 2 or 3 never strikes a body.

## Change

- `enemy_battle_hits.rs`: `swings_meet` tests Sora's swings against each actor's attacks before bodies are
  tested; types 2 and 3 strike no one.
- `object.rs`, `enemy_script.rs`, `enemy_battle.rs`: the reflect callback is given the attack that turned
  its own.
- Left out: Sora's spells and the members' attacks meeting attacks, and the recoil's flag 0x40, which keeps
  a turned swing from striking bodies.

## Checks

| Check | Result |
| --- | --- |
| Step 739: the Aura Sphere swing turns the ball | PASS: four times out of four |
| Step 739 played to its end | see T1564 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no findings in them) |
| Covering unit test | NOT RUN: neither kept test covers hits |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Claws and swings now turn each other everywhere. The fights won before were not played again.

## Verdict

PASS at run level for the ball of step 739. Play by hand NOT RUN.

## Next task

T1563.

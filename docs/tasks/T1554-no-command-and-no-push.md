# T1554: no command and no push where the script says so

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1554 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1553 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 755afe2f |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list7` (steps 353 and 356) and `runs/peteB` (step 392) before, `runs/finA` and `runs/boatG` after; routines in `dec8`; every use of the flag word in `use120.txt`; listings of all scripts |

## What was wrong

Two more bits of the flag word a script sets (T1553) were kept and not read: bit 6, which takes the
object's reaction commands away, and bit 2, with which nothing pushes it. In steps 353 and 356 a beaten enemy went on
offering "Finish" with its marker for some 200 ticks while its script had taken its commands away. In
Pete's last fight (step 392) Sora pushed Pete about while the scene changes, 189 ticks in one try,
where his script lets nothing push him.

## What the original does

- FUN_1403ba4c0: an object offers no command while it is dead, not posed yet, has bit 6, or its motion
  holds range 0x22.
- FUN_1403ba7d0: an object is not moved by a push when its weight is 0, it has bit 2, its motion holds
  range 0x1f, it is carried, or its mode says so (+0xc bit 2).

433 of the scripts read set bit 6, 44 set bit 2.

## Change

`Object::reacts` and `Object::push_fixed` (`source/game/enemy/src/object.rs`), asked by the search for
a command and by the pushes between an enemy and Sora, another enemy or a party member
(`enemy_battle.rs`).

## Checks

| Check | Result |
| --- | --- |
| Steps 353 and 356 played again (`runs/finA`) | PASS: both won on the first try; no command offered on an object whose script had taken its commands away (two tries of `runs/list7` had offered Finish so) |
| Pete in step 392 while the scene changes | PASS: moved by 189 pushes before (`runs/peteB`), by none in both changes after (`runs/boatG`); the fight was won later (`runs/platB`) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- FUN_1403baad0 (a talk or an event holds the object) and bit 13 of its class are not kept.
- A limit's camera pushes enemies by its own way, which does not ask yet.

## Verdict

PASS at run level for steps 353 and 356 and for the push in step 392. Play by hand NOT RUN.

## Next task

On through the list (T1527).

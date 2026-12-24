# T1555: a script that asks whether someone stands on a moving object is told

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1555 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T421, T628, T1554 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after f9f67918 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list7` (step 376, before), `runs/platB` (after); routine in `dec8`; every use of the word in `use9d8.txt`; listings of all scripts |

## What was wrong

Step 376 is fought on a platform that hangs on four cables. For ten seconds after a cable is cut, each
landing on the platform throws everybody on it up into the air, Sora too, and that is where the
enemies are then fought. The rewrite threw the enemies and left Sora on the floor, out of reach. The
script asks whether he stands on a moving object, and the answer was always no: the trap read a field
that nothing set. Told, the script gives Sora the jump it means for him, a leap 1000 high with motion
3, and the rewrite had no such motion for him outside the Pooh games.

## What the original does

Trap 1:254 `obj_is_ride` (FUN_14042c400) answers whether the object's +0x9d8 names an object: the one
whose mesh its last grounded move stood on (FUN_140409f30, FUN_140409e70). Four of the scripts read ask
it: the Groundshaker, the tram and the two forms of the hanging platform.

## Change

- `obj_is_ride` (`source/game/enemy/src/traps/query.rs`) reads what the object rides. The field nothing
  set is gone (`sysobj.rs`).
- Sora's own ride reaches the scripts (`Env::player_riding`, `env.rs`, `world.rs`; the room's in
  `enemy_battle.rs` and `enemy_script.rs`).
- A script's jump with motion 3 on Sora starts his own jump, of the height it asks for and not cut
  short by the button (`source/game/player/src/controller/reactions.rs`, `tick.rs`, `lib.rs`).

## Checks

| Check | Result |
| --- | --- |
| Sora after a cable is cut | PASS: each landing starts the script's leap (ticks 1033, 2706, 2820, 2936); 23 ticks after the first he is 480 higher and strikes there |
| Step 376 played again (`runs/platB`) | PASS: won on the first try, in 3420 ticks (the tries of `runs/list7` were all lost) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- A party member that a script asks about is still said to ride nothing, though members do (T628).

## Verdict

PASS at run level for step 376. Play by hand NOT RUN.

## Next task

On through the list (T1527).

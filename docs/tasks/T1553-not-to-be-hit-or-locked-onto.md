# T1553: an object its script keeps from being hit or locked onto

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1553 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1551 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 755afe2f |
| **State** | built; the fight that shows it is won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boatE` (before), `runs/boatF` (after), step 389; routines in `dec8`; every use of the flag word in `use120.txt`; listings of all scripts |

## What was wrong

When Pete goes down on his river boat his script says that he can't be hit and can't be locked onto,
and sends the boat out of control. The rewrite kept both words and read neither for a hit or for the
lock-on. Sora, swinging from the crane, struck Pete as well as the boat. Pete went down a second time,
the boat whirled again and rolled the crane with Sora still on it. The crane's script has no way out of
that: he hung there until the time was up. It happened in both tries at the same place.

## What the original does

- `obj_set_flag(3)` sets bit 3 of the object's flag word (+0x120). FUN_1403ba900 says that an object
  with it has nothing to hit. FUN_1403cff40 asks it for every object before the attacks are tested,
  and FUN_1403d2060 again for every attack but the two kinds that heal.
- `obj_set_flag(5)` sets bit 5. FUN_1403ba260, which the lock-on asks for its candidates and for the
  target it holds, says no with it.

544 of the scripts read set the first, 128 the second, nearly all bosses among them.

## Change

`Object::strikable` and `Object::lockable` (`source/game/enemy/src/damage.rs`), asked where attacks
meet a body (`enemy_battle_hits.rs`, the objects a script made in `enemy_script.rs`) and where the
lock-on finds and keeps its target (`enemy_target.rs`). `shared_enemies.rs` gives the other players of
a party the same.

## Checks

| Check | Result |
| --- | --- |
| Before (`boatE`) | Pete goes down at tick 1950 and again at 3365 (try 1); again at 3391 (try 2) |
| Step 389 (`boatF`, all of T1549, T1551 and T1553) | PASS: Pete goes down at tick 1949, nothing hits him while he is down, the crane lets Sora go when the boat recovers at 5739; won on the first try with 45 of 45 HP, tick 7967 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- An enemy's healing of an enemy goes by other ways here and was not looked at.
- The script call 6:10 asks FUN_1403ba900 too. The rewrite answers it with "an attack of the motion has
  landed", which does not fit what is read here. Left as it is: suspected, no fight has shown it.

## Verdict

PASS for the change and for step 389. Not compared by hand beside the original.

## Next task

T1554.

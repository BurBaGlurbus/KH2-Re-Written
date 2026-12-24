# T1547: an attack turned by a guard starts the act its table row names

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1547 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1541, T1543 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 52efaa73 |
| **State** | built, and seen in the fight that shows it |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boat5` (before), `runs/boat6` (after), step 389; routines in `dec8`; the attack table |

## What was wrong

Sora parries what Pete throws (Juggle Parry), and the prop just fell and left. Nothing could be
knocked back at Pete, so his fight could not be won.

## What the original does

- When a guard turns an attack (FUN_1403d2140), the attack's owner is told (FUN_140411060): the
  running act's own routine for it (FUN_1403caba0) and script trigger 0x13 get both attacks.
- Unless the attack passes guards (RefactSelf 2), the attack row's reflect motion plays with its push
  back (FUN_1403d4650; in the air a small jump back), and then the act the row names is started
  (+0x18, an offset to a name; FUN_1403eb2d0, FUN_1403cae60).
- 230 of the 2,713 rows name an act. 108 name `mode_revenge`, which is what the rewrite always
  started; 122 name another (`footwork`, `idle`, `down`, `change`), and some have no reflect
  motion at all, for which the rewrite did nothing.
- An attack a script made tells its own callback only, never the owner.

## Change

The attack table's reader keeps the name (`battle_tables.rs`), and a script object does all of the
above (`damage.rs`, `Object::reflect`), for Sora's guard and for a party member's.

## Checks

| Check | Result |
| --- | --- |
| Before (`boat5`) | 14 parries, no prop came back |
| After (`boat6`) | PASS: the parried prop is offered as Overhand, flies back and hurts Pete, 25 HP each time |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (no warning in the changed code) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

The Shadow, Soldier and Dusk that the rewrite plays by hand keep `mode_revenge`. The guard's attack
is handed to the script as a stand-in with its row number, owner and team only.

## Verdict

PASS for the change. Not compared by hand beside the original.

## Next task

T1548.

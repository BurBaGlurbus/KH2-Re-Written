# T1537: Large enemies and large bosses keep their own damage patterns (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1537 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it), T1536 |
| **Build/source identity** | local main at e852b1bb plus this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | built, and played in the fight that shows it, which is now won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra7` (before), `runs/hydra8` and later (after) (after); the constructors in `dec6`; the pattern and object tables in `room` |

## Fault

With T1536 in, Sora's plain hits left the Hydra (step 291) where it stands, but each combo finisher
still threw it back: from (-88, -801) to (-32, -1095) after the first, then to (-6, -1321) and to the
wall at (48, -1440).

## What the original does

A hit's reaction is looked up in the `patn` table of the battle data (`FUN_1403ee9b0`): each pattern
that is on for the struck object may put another reaction, or none, in place of the attack's own.
Which patterns are on from the start is the work of the object's constructor, by the type byte of its
object entry (`FUN_1403df930`):

| Type | Constructor | Patterns (+0xd10) | In the rewrite before |
| --- | --- | --- | --- |
| 3, boss | `FUN_1403f8da0` | 2, 10, 15 | the same |
| 12, large boss | `FUN_1404199f0` | those and 1 | 1 missing |
| 4, enemy | `FUN_140419e30` | none | the same |
| 21, large enemy | `FUN_14041ab50` | 7 | 7 missing |
| 13 | `FUN_14041a210` | 2 | missing |
| 23 | `FUN_14041a800` | 2 | missing |
| 3, 4, 12, 21 with target type 2 (+0x4a, "L") | `FUN_1403db840` | 15 | missing |

- Pattern 1's row leaves no reaction to any hit: a large boss never flinches and is never thrown.
- Pattern 7 counts while the object is on the ground: a throw becomes a flinch, a flinch a slide.
- Pattern 2 counts for a hit by a party member, and drops the usual reactions.
- With pattern 15 a plain hit by anyone but the leader does 1 at most (the reading of
  `FUN_1403d3ba0`).

In the object table 14 entries are of type 12, 21 of type 21 (all 21 with target type 2), 85 of types
13 and 23, and 17 ordinary enemies have target type 2.

## Change

- `source/data`: the object entry's target type is read.
- `source/game/enemy`: `Sysobj::set_class` takes it and sets the patterns above.
- `source/main`: the enemy catalogue, the scripted enemies and those a script makes hand it over.

## Checks

| Check | Result |
| --- | --- |
| The constructors above and the lookup, read whole; the table's rows; the object table | PASS |
| The Hydra's place after Sora's finishers, before | thrown to the wall in three |
| The same, after | 0 units in every run from `runs/hydra8` on |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (both; clippy's warnings are older code's) |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| A large enemy hit on the ground, played | NOT RUN by itself |
| By hand, and beside the original | NOT RUN |

## Uncertainty

- Fights won before this change had large enemies that flinched and flew too easily, and party
  members who hurt them too much. They are not played again for it: the change makes such fights
  longer, not impossible.

## Verdict

PASS for the change. Not compared by hand beside the original.

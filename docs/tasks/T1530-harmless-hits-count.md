# T1530: A mission counts hits that do no damage (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1530 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fights that show it), T1526 |
| **Build/source identity** | local main at a86813e8 plus T1527's test aid and this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | DONE 2026-12-22 |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/try1` (before), `runs/try3` (after), the mission scripts' listings in `msn/dis/`, the routines in `dec3/` |

## Fault

Twilight Town's first Dusks cannot be hurt: their mission turns on pattern 13 (no damage) for the
Dusk and ends when 30 hits have been counted. In the rewrite a hit under pattern 13 went
unreported, so the count stayed at 0 and step 58 (TT04_MS301) could not be finished: over 200
swings beside the Dusk in 18000 ticks. Step 18 (TT14_MS109), the same rule, took 7202 ticks and
most of Sora's HP.

## Change

`game/enemy/src/damage.rs`, `take_hit`: a hit under pattern 13 records who struck and counts as a
hit for the missions' OBJ_DAMAGE trigger, and does nothing else to the object. The original does so
on both ways out of its hit routine (`FUN_140410d60` calls `FUN_1403f47b0`, which runs trigger 6 of
each running mission). By the same routine a hit on an object with no battle sheet is reported too.

## Checks

| Check | Result |
| --- | --- |
| The hit routine and the report to the missions in the exe | PASS, read whole |
| The missions the story's steps name (172; 167 have a script), for the OBJ_DAMAGE trigger | 10 have one; only TT04_MS301 and TT14_MS109 turn on pattern 13 |
| Step 58 by play | PASS: won at tick 1175 by the count (signal 123), 19 of 20 HP; before, not finished at 18000 |
| Step 18 by play | PASS: won at tick 1101 by the count, 18 of 20 HP; before, 7202 |
| `rustfmt --check` on the file, `cargo clippy -p enemy` | PASS: no warning in the file |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand | NOT RUN |

## Uncertainty

Of the other eight missions with the trigger, steps 302 and 310 were won by play before this
change; the rest are played under T1527.

## Verdict

PASS at run level. Next: T1527, the fights.

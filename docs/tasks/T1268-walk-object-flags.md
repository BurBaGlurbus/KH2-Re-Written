# T1268: the story walk uses objects whose scripts set story flags (the Final Mix mushrooms)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1268 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1267 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 660aa629 |

## Ask

Stage B of "all flags and story 1:1". The thirteen `FM_KINOKO_*_PLAYED`
flags were off the walk. Each is set only by an object's own script:
the mushroom models `M_EX350_01..13` use trap 0:14 (FUN_14041db40) with
a literal flag.

## Findings

- The mushrooms are placed by ARD spawn sets (type 12) that the area
  scripts register. Hollow Bastion's are:
  - `b_80` in hb02, registered by btl program 2;
  - `b_81` in hb04, registered by btl program 1.

  Flag scripts write those programs:
  - 0x108b (hb_event_507) gives hb04 btl 1, and 0x106b (516_END) takes
    it away, so mushroom 9 stands there only between events 507 and 516;
  - 0x10a1 (ROXAS_KINOKO_ON) gives hb02 btl 2, and 0x10bd
    (ROXAS_KINOKO_CLEAR) takes it away.
- Mushroom 13's mission (HB02_KINOKO_ROX) is started by the object, so
  its PLAYED flag comes before the mission's MISSION_COMPLETE entry.
- Across all models, one other object sets a story flag with trap 0:14:
  the rock F_HB070 (0x10a4 FM_MAP1_ROCK_OFF). An entry of its area
  (hb21 evt 2) also sets that flag.

## What changed

In `area::story_chain` (a development aid, not a game rule):
- `place_object_flags` lists the story flags the objects of a place's
  active spawns set. It reads:
  - the ARD spawn sets the area script registers (not op 9's deferred
    ones);
  - each entity's 00objentry model;
  - the model's type-3 scripts, through `script_flag_traps`. That
    function moved here from the census example.

  The results are cached in `Objects`, by spawn registrations. A source
  can keep the cache between walks (`take_objects`/`keep_objects`); the
  census does, for its flag table.
- The player uses such an object:
  - before he walks on to another area of the world;
  - before he fires an entry that leaves the world;
  - before he goes to the world map from it;
  - before a mission result is raised at the object's place;
  - after the ending, in any world he has been to.

  The step skips a flag that an entry of the same area sets in any
  program; that entry sets it instead.
- `Reach::Object(flag)`: the census prints `OBJECT sets …`, and the F3
  page shows "an object sets …".

## Evidence

Private, in kh2-story-flags-out:
- `census30.txt` … `census36.txt` and `flagtable16.tsv`;
- the spawn listing and op-1 program writes, from temporary census
  traces that were removed.

| | T1267 | now |
| --- | --- | --- |
| story flags ever set on the walk | 1073 | 1086 |
| story flags set at the walk's end | 1065 | 1078 of 1453 |
| mushrooms played on the walk | 0 | 13 of 13 |
| setter exists, walk never reaches it | 74 | 61 |
| `--flag-table` run time | ~5 min | ~5.5 min |

The walk takes 4.2 s, up from 0.5 s, because it reads the places' spawns
and object scripts.

## Checks

| Check | Result |
| --- | --- |
| rustfmt on the changed files | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p main --no-deps --all-targets --locked -- -D warnings` | PASS |
| census walk and `--flag-table` | PASS (counts above) |
| full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Whether a script's trap 0:14 runs is not checked: a branch or a mission
  result may guard it. The walk assumes the player uses the object once
  it stands there.
- When the player meets each mushroom is the walk's choice, made by the
  rules above. The game leaves that to the player.

## Verdict

PASS for the mushrooms on the walk. FAIL for "every flag 1:1": the
Twilight Town job totals, the Port Royal ship stages and the one-off
branches remain.

## Next

The Day 2 job total. The TT06/TT07 job missions' end routines set
206_END_work01/02_xx/03 by the job total (trap 1:0x105 against 200, 800,
1200 and 2000). Those flags open Hayner's three Day 2 talks in tt08,
programs 12–14, and those talks set 207_END_L. That is the one flag the
walk still guesses.

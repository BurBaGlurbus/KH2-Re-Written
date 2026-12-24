# T1267: the Coliseum cups on the story walk

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1267 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1266 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 6b5fc769 |

## Ask

This is stage B of "all flags and story 1:1". The eight Coliseum cup
clears (`he_colosseum_1..8_CLEAR`) were off the walk. They are set by
the MISSION_COMPLETE entries of the he09 battle programs 189–196. No
area entry jumps to those programs: the cup screen's Yes jumps there
(FUN_14030a3b0).

## Findings

- The cup screens (`he_co`, `he_co2`) are already ported in
  `visual::world_menu::HE_CO/HE_CO2`, from the exe tables
  0x1405bb040..0x1405bb230. Each cup row needs a menu flag:
  - the regular cups: 0x61, 0x69, 0x63, 0x64;
  - the Paradox cups: 0x65, 0x6a, 0x67, 0x68.

  Yes jumps to battle program 0xbd..0xc4, entrance 1 for the first round.
- On the walk, world events set 0x61, 0x63 and 0x69 (seen with a
  temporary trace in `set_menu_flag`). The other cup flags follow once
  earlier cups are won.
- 0x6a, 0x67 and 0x68 come from FUN_1403e66c0 (`Progress::check_levels`).
  They need the Drive forms and the summons at level 5 or 7, and 0x68
  also needs the cup and Final Mix flags. The walk never raised those
  levels.

## What changed

All in `area::story_chain` (a development aid, not a game rule):
- `CUPS`: each cup's menu flag and battle program, from the screen
  tables.
- `cup()`: the first offered cup whose program still has a flagged entry
  waiting. The walk raises that entry (the cup's MISSION_COMPLETE) in
  the arena. It runs after the guess-free world-map steps and before any
  guess. It raises WORLD_EXIT first when the walk leaves another world.
- After the ending, when nothing else fires, the walk raises the Drive
  forms and the summons to level 7 once and runs `check_levels`. This
  opens the last Paradox cups.

## Evidence

Private, in `kh2-story-flags-out`: `census28.txt`, `census29.txt`,
`flagtable14.tsv`.

| | T1266 | now |
| --- | --- | --- |
| story flags ever set on the walk | 1064 | 1073 |
| story flags set at the walk's end | 1056 | 1065 of 1453 |
| Coliseum (he) on the walk | 73 | 82 |
| setter exists, walk never reaches it | 83 | 74 |

The walk wins the eight cups after the ending, at hops 1127–1138.

## Checks

| Check | Result |
| --- | --- |
| rustfmt on `story_chain.rs` | PASS |
| `cargo clippy -p area --all-targets --locked -- -D warnings` | PASS |
| census walk and `--flag-table` | PASS (counts above) |
| a room run of a cup through the screen | NOT RUN (not changed here) |
| full test suite | NOT RUN (owner's rule) |

## Uncertainty

- The walk wins each cup in one go and keeps no cup record (rounds
  reached).
- The level-up after the ending is the walk's assumption about the
  player, not a traced rule.
- The cups come after the ending only because the walk reaches them that
  late. The game opens the first three during the story.

## Verdict

PASS for the cups on the walk. FAIL for "every flag 1:1": the Final Mix
mushrooms, the Twilight Town job counts, the Port Royal ship stages and
the one-off branches remain.

## Next

- The Final Mix mushroom objects (M_EX350, traps 0:14).
- The Day 2 job total.

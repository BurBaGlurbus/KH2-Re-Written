# T739 — Creator Kit: new spells

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Fourth part of burba's creator tool ("adding new attacks, magic and abilities,
animation"). Gate: none advanced; rewrite design. Prerequisites: T736 to T738. Build identity: branch
`wt/creator-tool` at `d6f61078`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM,
read only.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`kit-spell\mods\dark`: the test mod; `spell-base`,
`spell-made`, `spell-menu` with their `.jsonl` logs and captures; `spell-made-sheet.png`; `run-room2.sh`,
`spell_events.py`).

## What the game holds, and what a seventh spell needs

- A spell is a `magc` record of `00battle.bin` (magic type 0 to 5, tier, the effect file, the element item whose
  count is the tier, the command, the cast animations), a command row of `03system.bin` (`cmd`: Execute 2, the
  magic type as argument, the MP cost, the name's message) and attack rows (`atkp`).
- What a spell does is one of six programs in the rewrite's `source/game/player/src/magic.rs`, chosen by the magic
  type, each naming its attack rows itself. The numbers row (`pref/magi` of `03system.bin`) is picked by tier,
  finisher and Drive form, and is shared: each program reads its own fields of it.
- So a new spell cannot be data alone. The data that has a table goes into the tables; which program a new magic
  type runs, and its changes to the numbers row, are given to the spell code in memory.

## Changes

- `data::creations`: `SpellCreation` and `SpellNumbers`; the set numbers spells with the next magic types, the next
  command ids, one message and one attack row id per copied row (after the attacks' and abilities' numbers);
  `apply` adds the `magc` record, the copied attack rows with the power scaled, the command row and the name.
- `source/creator`: the spell recipe (`create/magic/*.json`: `name`, `like`, `tier`, `cost`, `power`, `element`,
  `numbers` by name), the six behaviours with their attack rows and nameable numbers, the schema, `kh2create add
  spell`, `kh2create list spells`, `check` over spell recipes, the guide's section.
- `source/main`: `mods::created_spells`; `magic_room.rs` (marked rewrite design): the Magic list shows created
  types after the six, a created spell is owned with no element item, a cast of one runs its base's program with
  the row changed, its volumes and heals use its own attack rows; Magic Lock-On goes by the program. The six
  programs are untouched but for a `serial` accessor. `KH2RW_TOUR_CREATED` makes the magic tour cast a created
  spell in place of the spell it is like.
- The one recipe test now builds a spell on synthetic `magc` and `cmd` tables too.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (extended: magic type 1, command 10, message 7, the copied record, command row and attack row at twice the power) | PASS (1 test) |
| `kh2create list spells`: 18 lines, the six spells at three tiers with name, MP cost, attack rows and numbers | PASS |
| `kh2create add spell`, then `check`: good, exit 0; a number the copied spell does not have: the field and the names it has, exit 1 | PASS |
| Magic tour, first 330 ticks, no created cast: Fire is command 120, 12 MP, hits with row 502 from tick 121 to 161 | PASS (baseline) |
| The same with the test mod ("Dark Fire": like fire, tier 1, cost 20, power 200, duration 60) cast in Fire's place: magic type 6, command 797, 20 MP, hits with row 2066 from tick 121 to 159 and for more than Fire's; Blizzard after it unchanged | PASS |
| Command deck tour, tick 26: the Magic list shows the six spells and "Dark Fire" as a seventh row | PASS |
| Picking the new spell from the list by hand; a spell like each of the other five; Cure's party list for a created cure; a created spell during a Drive form | NOT RUN |
| Two created spells, eight or more rows in the Magic list, a save made with the mod on and loaded without it | NOT RUN |
| Linux, Android, a packaged build | NOT RUN |

Both short tour runs ended with exit code 1, with and without the mod: the frame limit cuts the tour before its
own end.

## Uncertainty

- Only a spell like Fire at tier 1 was cast. The other five programs take the same path in the code (the base's
  program, the changed row, the remapped attack rows) but were not run.
- The names given to the numbers come from reading the spell programs. Blizzard's `turn` and Thunder's
  `ground_reach` are the least certain.
- `list spells` shows an attack row's power at the tier's sub-number; whether every program hits with exactly that
  sub-row was not checked beyond Fire.
- A created spell is not in Customize or on the shortcut menu, costs no element item, and is owned by everyone who
  turns the mod on. Donald's spells are not covered.

Next: names in place of numbers in attack recipes; `kh2create` beside the launcher in `build.bat`; animation
(retiming and joining existing motions).

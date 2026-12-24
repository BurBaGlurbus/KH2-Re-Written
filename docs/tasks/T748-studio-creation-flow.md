# T748 — KH2 Mod Studio: one linear creation flow for every kind of thing

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba, 16:09Z, project thread, a list of changes for the mod maker, then "just add everything" (build it, not a document): no "Later" phase, one build order by dependency; every part of KH2 creatable from a start, each kind with a full flow (items and potions, Keyblades, abilities, magic, enemies and bosses, characters and forms, Drives, limits, summons, maps, cutscenes, music and sound effects, menus and text); the same steps for every kind (Basics, Stats, Effects, Animation, Hitboxes where they apply, Test) with detailed controls behind "Show more"; a streamlined window with fewer panels and one linear path (choose a type, fill each step, test, publish) with Play one click away; the existing sections kept. Gate: none advanced; rewrite design.

Prerequisites: T736-T744. Build identity: branch `wt/creator-tool` from `03826238`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM (Steam build 15194255), read only.

Private evidence, outside Git: the session's scratch folder (`mods-a`, `mods-b`: synthetic mods folders made by the
Studio's script; `shots`: the program's pictures; `game-hp`, `game-enemy`: the proof mods) and
`%USERPROFILE%\kh2-mods-out\flow-base`, `flow-hp`, `flow-enemy` (captures, `.jsonl` logs and `.err` of the three
test-room runs).

## Changes

- `source/main/src/creator_app/flow.rs` (new): the flow. `Make` (13 kinds), `Step` (Basics, Stats, Effects,
  Animation, Hitboxes for abilities and magic only, Test, Publish), `Reach` (each step says whether what it sets
  works in the game, goes into the game's files untried, is not in the game yet and why, or has nothing to set).
  The type picker ("What do you want to make?"), the list of things in the project with Add another, and the step
  page: a step bar, Back/Next, Play (or Stop/Reload) on every step, the step's rows as a short form with minus/plus
  on numbers, "Show more (n)" for the detailed rows, the row's help and the check against the game. Test: Play,
  Play from title, Check the project and the log. Publish: title, description, cover, tags, version and its note,
  Export .kh2mod, and the full page under Show more. Each new thing starts as a copy of a sensible original of the
  game (Potion, Kingdom Key, the Shadow, Sora, Valor, the first limit and summon, the first room and music found).
- `creator_app.rs`, `shell.rs`, `actions.rs`, `draw.rs`, `pages.rs`, `info_pages.rs`, `output.rs`, `workshop.rs`: the
  ribbon is Home (Project, Make, Edit, Test, Publish, Settings), View (Panels, Editor: Classic editor and Game assets,
  Display) and Help; the Model and Test tabs and every "coming later" page are gone. Explorer, Properties and
  Output start hidden (once, for an existing settings file too: `flow_layout`); the Output opens itself on an error.
  The sidebar lists the project's things, Add another and Publish. The many-panel editor is kept under View >
  Classic editor (`classic`). A new Studio project no longer holds the command's example attack; a blank one opens
  on the type picker. Script tokens `make:<kind>`, `step:<n>`, `more`, `picker`, `list`.
- Table recipes (`source/creator/src/tables.rs`): `create/enemies`, `create/characters`, `create/drives`,
  `create/limits`, `create/summons`. Each holds a copy of one record of the game's table (`enmp`, `plrp`, `fmlv`,
  `cmd`) with the creator's changes (`records`), the game's own (`game`) and optional message changes (`texts`). The
  game reads each as the `listpatch` of that table an OpenKH mod makes (`tables::list_edit`, read in
  `mods::creator::read_edits`). `data::game_lists::records` reads a table's records by OpenKH's field names.
- Item recipes gain an optional `entry`: changes to the item's own record (`Items` of the `item` list): a potion's
  effect amount (item +4, which `test_room/item_room.rs` reads as the amount), the icon glyph, the menu picture and a
  weapon's model entry (`keyblade_board.rs` maps +4 to the weapon entry). The Studio writes the game's record as
  `game.entry`.
- Maps (`create/maps`) and sounds (`create/sounds`) name the game file they replace; the user's own `.map` or `.scd`
  is copied into the mod's `files` under the game's path, which the loader already replaces. Cutscene plans
  (`create/cutscenes`) are kept with the project and reach nothing.
- `creator::game::table_rows`: the records and files the flow starts from (enemy rows, with the four names the
  rewrite's code gives; party members' and forms' records; the Drive forms' levels; limits and summons with their
  command and name; every item record; rooms, music and sound banks the install has, found by name).
- `kit::recipe_problem` and `kit::check`: item and table recipes are made into the installed game's table the way
  the game makes them, and must change the entry in place.
- `.kh2mod` is unchanged. Everything new in a mod is a new folder under `create` or a new key of an item recipe;
  a mod without them loads as before.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt` on `main`, `creator`, `data` | PASS |
| `cargo clippy -p main -p creator -p data --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p creator --lib table_recipe` (new: a synthetic `enmp` table, one record changed through the recipe, its YAML and the game's own list writer; the other record and fields kept) | PASS |
| Scripted runs of the debug Studio (`KH2RW_CREATOR_KEYS`) on synthetic mods folders: a blank project opens on the picker; each of the 13 kinds made and its steps shown, Show more opened, Test and Publish steps, the list; the potion's effect amount and the Shadow's HP stepped; every recipe checked against the install ("Ready: the installed game's files take it") | PASS |
| Values read from the install match the game: the Potion's effect amount 40 with its description "Restores 40% of the target's HP"; Valor's level abilities (Auto Valor at 2, Combo Plus at 4 and 6) | PASS |
| Test room (`--growth-tour`, debug game of this branch) with a Characters recipe (Sora Hp 20 to 99, Mp 100 to 200): "Mods on: HP test (1 file replaced)"; the log's `max_hp` 104 and 164 where the run without the mod has 25 and 85, `max_mp` 200 where it has 100 | PASS |
| The same with an Enemies recipe (the Shadow's HP 50% to 200%): the enemy's `hp` 40 where the run without has 10 | PASS |
| Drive, limit and summon recipes, item `entry` changes (effect amount, icon, picture, model) in play | NOT RUN (built against the install's tables only) |
| Maps and sounds with a real file of the user's; the file picker | NOT RUN |
| Play pressed from the Studio, a person at the mouse | NOT RUN (a scripted run does not start the game) |

## Uncertainty

- Items and Keyblades take the place of one of the game's items: an item's count lives in the save (item +0x12), and
  no free place for a new one is known, so a brand-new item is not offered.
- A custom ability cannot be tied to a Keyblade yet: its item number is given only as the game loads the mod.
- A spell's own effects, sounds and animation, an enemy's moves, a character's look, a form's moves, limit damage
  and cutscenes have no writer; their steps say so.
- Limit and summon rows are the commands of the `limt` table's entries; a summon row is the summon's team attack.
- Whether the `cmd` cost of a limit is what the rewrite's limit menu charges has not been watched.

## Verdict

PASS for what is listed as PASS; the rest NOT RUN, as listed.

## Next

A person's pass over the flow and Play pressed from it; items in play (a potion's amount, a Keyblade's model); a
writer for a spell's own effect file; motion import (model import before new Keyblade models, characters and maps).

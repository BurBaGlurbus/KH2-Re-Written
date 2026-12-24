<h1 align="center">Recipes you can write by hand: synthesis, puzzle pieces, the Journal, Gummi parts and scripts</h1>

<p align="center">
  <b>Small JSON files that change the game's tables by name.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [How a recipe is read](#how-a-recipe-is-read)
- [Synthesis (`create/synthesis/`)](#synthesis-createsynthesis)
- [Puzzle pieces (`create/puzzles/`)](#puzzle-pieces-createpuzzles)
- [The Journal (`create/journal/`)](#the-journal-createjournal)
- [Gummi parts (`create/gummi/`)](#gummi-parts-creategummi)
- [Scripts (`create/scripts/`)](#scripts-createscripts)
- [Not there yet](#not-there-yet)

</details>

A mod's `create` folder holds **recipes**: small JSON files that say what to change. The
game reads them when it loads the mod and makes the change to its own tables as it reads
them from your installed copy. A recipe never holds a game file, and nothing on disk is
changed: turn the mod Off and the game is as it was.

Most recipe kinds (`create/attacks`, `magic`, `items`, `text`, `enemies`, `characters`,
`drives`, `limits`, `summons`, `feel`, `progression`, `maps`, `worlds`, `missions`,
`cutscenes`) are written by Mythril Studio, and its `docs/creator-kit.md` describes them.
The five kinds on this page are small enough to write in a text editor:

| Folder | What it changes |
| --- | --- |
| [`create/synthesis/`](#synthesis-createsynthesis) | The Moogle shop's recipes, collection lists and levels |
| [`create/puzzles/`](#puzzle-pieces-createpuzzles) | Where the Journal's puzzle pieces lie |
| [`create/journal/`](#the-journal-createjournal) | Rows of the Journal's tables: reports, characters, story, album, ... |
| [`create/gummi/`](#gummi-parts-creategummi) | Gummi blocks' cost and their parts' numbers |
| [`create/scripts/`](#scripts-createscripts) | The AI script of an enemy or another object |

## How a recipe is read

- A recipe is one `.json` file in its kind's folder: `create/synthesis/cheap-key.json`.
  The file's name is yours to choose. Files are read in name order.
- `"name"` is optional: it names the recipe in the game's messages.
- The four table kinds share one shape: `"table"` picks the table and `"rows"` is a list
  of rows. A row first says **which row** (its id, or `"row"`: its place in the table,
  counting from 0) and then the numbers to change. **Every number you leave out stays as
  the game has it.**
- Numbers are plain whole numbers (`12`, not `"12"` or `0x0c`); the tables below give the
  range of each. The two scales of a Journal character are decimals (`1.5`).
- A recipe with a mistake (a name the table does not have, a number out of range, a row
  that changes nothing) is left out, and the **MODS** screen says which file and why. A
  recipe that is read but cannot be made on your installed game (a row the table does not
  have) is skipped when the table is read, with a line in the game's log.
- Two mods can change different rows, or different numbers of one row, of the same
  table. When two change the same number, the mod higher in the list wins.
- One recipe changes up to 256 rows; a recipe file is at most 256 KB.

The ids these tables use (items, texts, story flags, objects) are the game's own numbers,
the ones Mythril Studio and OpenKH's tools show. A text of your own is made with a
`create/text` recipe.

These recipes change the tables of the English game files (`menu/us/...`), as the text
and item recipes do. The synthesis, puzzle piece and Gummi tables are the same in every
language, so that covers them; the Journal reads its tables from the language the menus
are in, so a Journal recipe shows only when the game's language is English.

## Synthesis (`create/synthesis/`)

Three tables: `"recipes"`, `"lists"` (the collection lists that give rewards) and
`"levels"` (the Moogle's levels).

```json
{
  "name": "Easier key",
  "table": "recipes",
  "rows": [
    { "id": 900, "rank": 1, "materials": [[901, 2], [902, 1]] }
  ]
}
```

(The numbers in this page's examples are made up. Use the ids of your own game.)

### `"table": "recipes"`

A row is found by `id`. An `id` the table does not have yet is **added** as a new recipe,
with every number you leave out at 0.

| Field | Range | What it is |
| --- | --- | --- |
| `id` | 0 to 65535 | The recipe item that teaches it. A Free Development recipe has an item of its own here too, which the player never holds |
| `unlock` | 0 to 3 | 0: taught by handing the recipe item to the Moogle. 1, 2, 3: comes with Free Development 1, 2, 3 |
| `rank` | 0 to 3 | C, B, A, S |
| `item` | 0 to 65535 | The item it makes |
| `upgraded` | 0 to 65535 | The item it makes with a Serenity material added; 0 for none |
| `materials` | up to 6 pairs | `[[item, count], ...]`: each material and how many. Giving `materials` replaces the whole list |

Limits:

- The save keeps what the player knows of **32 recipes**. A recipe that would be the
  33rd is not added, and the whole recipe file is skipped. Changing the game's own
  recipes always works.
- A material is an item from 1 to 32767 and a count from 1 to 65535.
- A new recipe needs every field: a recipe with no `item` or no `materials` makes
  nothing.

### `"table": "lists"`

A row is found by `"row"`, its place in the table from 0. Rows cannot be added: the save
keeps one bit for each list the game has.

| Field | Range | What it is |
| --- | --- | --- |
| `text` | 0 to 65535 | The list's text |
| `reward` | 0 to 65535 | For an item reward, the item. For an unlock: 0 Free Development 1, 1 Free Development 2, any other the synthesis flag it sets |
| `kind` | 0 to 255 | 0 an item reward, 1 an unlock |
| `material_type` | 0 to 255 | Which materials count: 0 to 14 one type, 15 or 16 any, 17 every type but 9 to 11, 18 types 9 to 11 |
| `material_rank` | 0 to 255 | 0 to 3 one rank (C, B, A, S), 4 or 5 any |
| `count_kinds` | 0 to 255 | 0 counts how many were ever handed over; anything else, how many different kinds |
| `count` | -32768 to 32767 | How many it takes |
| `flag` | -32768 to 32767 | The progress flag a shop unlock sets |

### `"table": "levels"`

A row is found by `"row"`: 0 is the level the Moogle starts at. Rows cannot be added.

```json
{ "table": "levels", "rows": [ { "row": 1, "exp": 40 } ] }
```

| Field | Range | What it is |
| --- | --- | --- |
| `name` | 0 to 65535 | The level's name text |
| `description` | 0 to 65535 | Its description text |
| `bit` | whole number | The synthesis flag reaching it sets |
| `exp` | 0 to 4294967295 | The EXP it takes. The Moogle's EXP stops at 99999 |

Not possible: the EXP each material rank gives and the Bright material factor (the
fourth list of the file) have no recipe.

## Puzzle pieces (`create/puzzles/`)

One table, so `"table"` is left out. Each row is one piece of one of the Journal's
puzzles, found by `puzzle` and `piece` together.

```json
{
  "name": "Piece by the fountain",
  "rows": [
    { "puzzle": 1, "piece": 5, "world": 2, "room": 12, "set": 4 }
  ]
}
```

| Field | Range | What it is |
| --- | --- | --- |
| `puzzle` | 0 to 255 | Which puzzle (the game's first is 0) |
| `piece` | 0 to 255 | Which tile of the finished picture: row x columns + column |
| `name` | 0 to 65535 | The piece's name text, as the table holds it: a system text's number plus 32768 |
| `world` | 0 to 255 | The world it lies in |
| `room` | 0 to 255 | The room |
| `set` | 0 to 255 | The first parameter of the piece object in that room's spawn set: this is how a piece in the room finds its row |
| `flag` | 0 to 65535 | The story flag from which the Journal lists it; 0 for always |

Limits:

- Only pieces the game has can be changed. A `puzzle` and `piece` the table does not
  hold is refused: the save has no place for a new piece.
- A recipe moves the **row**, not the object. For the piece to be picked up in another
  room, that room's spawn set needs a puzzle piece object whose first parameter is `set`
  (an OpenKH `spawnpoint` asset can put one there).
- Where the game has two rows for one piece, the first is the one changed.
- The puzzles themselves (their pictures, names and prizes) are rows of the Journal's
  `"puzzles"` table, below. A new puzzle cannot be added.

## The Journal (`create/journal/`)

Rows of the tables Jiminy's Journal is built from. Every row is found by `"row"`, its
place in its table from 0, and **rows cannot be added or removed**: the save keeps bits
and counters for the rows the game has.

```json
{
  "name": "Report 3 retitled",
  "table": "reports",
  "rows": [
    { "row": 2, "title": 700, "text": 701 }
  ]
}
```

A name, title, text, caption, summary or the like holds a text's number, in the message
files the Journal reads; a "flag" is a story flag; "world" is the Journal's own world
number, not the game's.

| `"table"` | What a row is | Fields |
| --- | --- | --- |
| `reports` | An Ansem Report | `item` (the report item that shows it), `title`, `text` |
| `characters` | A character, Heartless or Nobody entry | `world`, `image` (the face picture's place in its file), `frame` (portrait frame 0 to 5), `bit` (its seen bit), `name`, `description`, `origin` (0 for none), `object` (the model shown), `motion`, `flags`, `small_x`, `small_y`, `small_turn` (degrees), `big_x`, `big_y`, `small_scale`, `big_scale` |
| `story` | One step of a world's story | `world`, `summary`, `objective`, `entry` (the Story page's text), `flag` (the story flag that reaches the step) |
| `album` | An Album photo | `world`, `flag` (unlocks it), `title`, `caption` |
| `missions` | A Missions row | `world`, `heading` (its category's heading), `text`, `flags` (bits: how it is checked), `available` (the flag that lists it), `record` (the minigame record it reads), `threshold` (the time or score to reach), `done` (the flag that completes it) |
| `minigames` | A Minigames row | `world`, `name`, `label` (the value's label), `record` (the minigame record shown) |
| `limits` | A Limit's row | `id` (its command), `name`, `description` |
| `puzzles` | A puzzle | `name`, `reward` (the item it gives) |
| `worlds` | A Journal world | `world`, `name`, `name_2`, `unlock` (the story flag that lists it), `alt_name`, `alt_name_2`, `alt_flag` (the story flag that switches to the other names) |

Ranges: `world` in `characters`, `story`, `album` and `worlds` is -128 to 127; `image`
and `frame` 0 to 255; the `small_` and `big_` places and the turn -32768 to 32767; the two
scales are decimals (`1.5`); every other field is 0 to 65535.

Limits and what is not possible:

- English only, as said above.
- The pages' layouts (which characters stand where on a world's page), a photo's picture
  file, a puzzle's picture file and shape, and a world's page file are not numbers of a
  row, and have no recipe. Replace the files themselves under `files/` for those.
- The game checks nothing about what a number means: a `text` that names no message
  shows an empty line, and an `object` the game does not have shows no model.

## Gummi parts (`create/gummi/`)

Two tables: `"blocks"` (every block a Gummi ship can be built from) and `"parts"` (the
numbers a kind of block brings to the ship).

```json
{
  "name": "Cheap armor",
  "table": "blocks",
  "rows": [ { "id": 40, "cost": 15 } ]
}
```

```json
{
  "table": "parts",
  "rows": [ { "kind": 300, "hp": 250, "flight_attack": 20 } ]
}
```

`"blocks"` rows are found by the block's `id`:

| Field | Range | What it is |
| --- | --- | --- |
| `cost` | -32768 to 32767 | What the block costs of a ship's cost limit |
| `attack` | -32768 to 32767 | The attack it adds in ship select when it is one of a ship's parts (the blocks after the plain ones) |

`"parts"` rows are found by the block's `kind`:

| Field | Range | What it is |
| --- | --- | --- |
| `hp` | -32768 to 32767 | The HP it adds to the ship |
| `attack` | -32768 to 32767 | The attack a plain block of this kind adds in ship select |
| `flight_attack` | -32768 to 32767 | What it adds to the ship's attack in flight: a shot's damage is multiplied by 1 + the ship's total / 100, kept between 0.1 and 10 |

Limits and what is not possible:

- Only blocks and kinds the game has: a row whose `id` or `kind` is not in the table is
  refused, and nothing is added. A block's other numbers (its kind, its stock item, its
  icon) are left alone because other tables point at them.
- No recipe for ability blocks' numbers, enemy ships, shots, routes, ranks, treasures or
  blueprints.

## Scripts (`create/scripts/`)

Enemies, bosses and many other objects act by an AI script kept in their model file. A
script recipe replaces one object's script, whole, with one you wrote as text.

```json
{
  "name": "Patient Shadow",
  "model": "M_EX010",
  "file": "assets/data/shadow.bdscript"
}
```

| Field | Needed | What it is |
| --- | --- | --- |
| `model` | yes | The object's model: the file `obj/<model>.mdlx` whose script is replaced |
| `file` | yes | A text file of your mod, by its path from the mod's top (keep it under `assets/data/`), holding the script |

The text is OpenKH's bdscript form, the same an OpenKH mod's `bdscript` asset uses: a
header between two `---` lines, then the code.

```
---
Name: made
WorkSize: 8
Triggers:
- Key: 3
  Addr: start
---
section .text
start:
 push 5
 drop
 exit
```

The game assembles the text when it reads the recipe. A text that does not assemble, or
that assembles to a script whose header the game cannot read, leaves the recipe out and
the Mods screen says why.

Limits and what is not possible:

- **The whole script is replaced.** There is no recipe that changes a few lines of the
  game's script and keeps the rest. To change how one of the game's enemies attacks
  without writing its whole script, use an enemy recipe's attack pattern (Mythril
  Studio).
- The script text must be your own work. Do not put a script taken out of the game's
  files into a mod ([MOD-TERMS](MOD-TERMS.md), rule 4).
- The model must have a script already: for a model with none the change is skipped, with
  a line in the game's log.
- Every object that uses the model gets the script.
- The text file is at most 1 MB. `%include` is not read.
- The game checks that the script assembles, not that it makes sense: a script that calls
  what the object does not have does nothing or stops.

## Not there yet

- Gummi routes and enemy waves: the game reads them, but nothing writes them back.
- Journal page layouts, and adding rows to any Journal table.
- Changing part of a script in place.

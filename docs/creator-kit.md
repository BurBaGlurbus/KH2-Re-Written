# Creator Kit (design)

A tool for making new things for the game, not only replacing files: attacks, abilities, spells and animations. It is
an addition of the rewrite. The original has no such tool, and nothing here is a claim about the original.

Status: on branch `wt/creator-tool`. **Built:** attack recipes (T736); the `kh2create` command with `new`,
`add attack`, `check`, `list attacks` and `pack`, with the guide it writes into each mod (T737); the ability that
unlocks an attack, `list abilities` and `preview` (T738); spell recipes, `add spell` and `list spells` (T739);
an attack's animation speed and `list animations` (T740); names in place of numbers in attack recipes (T741);
the window, `KH2RW Creator Kit.exe` (T742), laid out as a workspace with a timeline and "Test in game" (T743);
item and text recipes (T744); the window as KH2 Mod Studio, `KH2 Mod Studio.exe`, a mod maker (not a mod manager)
laid out with a ribbon, a sidebar, an Explorer, Properties and an Output (T744, follow-up of 2026-11-20).
**Plan:** everything else on this page. Sections marked
**Plan** are not built.

## Who it is for

- A person who wants a new attack without learning table layouts or hex ids.
- An AI assistant asked to "make me a spinning finisher": it must be able to do the whole job by editing text files
  and running commands whose answers it can read.

Both get the same three things: small plain files that describe a thing by name, a command that explains every
mistake in words, and a way to see the result in the game.

## How the game defines these things

Found by reading the rewrite's own code, which follows the installed game's data:

| Thing | Where it lives in the game's files | New ones need engine code? |
| --- | --- | --- |
| Which attack plays, and when | A `ptya` record in `00battle.bin`: distance and height bands to the target, ground or air, finisher or not, the animation's number, the ability that unlocks it (`source/game/player/src/ptya.rs`) | No |
| The animation | A slot of the character's motion set (`obj/P_EX100.mset`), four slots per animation number (`data::motion::motion_set_index`) | No |
| When it hits | Range trigger 10 on the same slot of the weapon's motion set: start frame, end frame, attack row id (`source/main/src/test_room/character_kit.rs`) | No |
| Damage, element, knockback | An `atkp` row in `00battle.bin` (`data::battle_tables::Attack`, written by `data::game_lists`) | No |
| The ability that unlocks it | An `item` row of type Ability in `03system.bin`, its name and help text in `msg/<language>/sys.bar` | No |
| A spell's row: cost, command, animations, effect file | `magc` in `00battle.bin`, `cmd` in `03system.bin` | No, for a variant of an existing spell |
| What a spell does once cast | Six behaviours written in code (`source/game/player/src/magic.rs`) | Yes, for a new behaviour |

So new attacks and abilities are data only. A new spell is data only while it reuses one of the six behaviours.

## A creation is a recipe

A mod made with the kit has a `create` folder beside `mod.json`:

```
my-mod/
  mod.json
  logo.png
  create/
    attacks/sky-breaker.json
    abilities/...
    magic/...
    animations/...
  CREATING.md        the guide for people and for an AI, written by `kh2create new`
```

A recipe holds no ids for the new thing. The attack recipe as built (`source/creator/src/recipe.rs`, schema in
every mod's `create/schemas/attack.schema.json`):

```json
{
  "name": "Sky Breaker",
  "for": "sora",
  "animation": "ground-finisher-1",
  "like": "ground-5",
  "when": { "air": false, "finisher": false, "distance": [0, 300] },
  "hits": [ { "frames": [23, 38], "like": "ground-finisher-1", "power": 400 } ],
  "unlock": { "ability": "Sky Breaker", "help": "A rising swing that hits hard.", "ap": 2 }
}
```

`animation`, `like` and a hit's `like` point at things the game already has, by name or by number, found with
`kh2create list attacks`. The names are the kit's own (`data::creations::attack_names`): an attack that needs an
ability is named after it (`guard-break`), the others by where they are used (`ground-5`, `air-finisher-2`). `unlock` makes a new action ability the attack needs: an item row of the ability kind modelled on the
game's first action ability, with a free ability bit (the installed game uses bits up to 198 of 256, so 57 are
left for all mods together), its name and help text added to every language's `sys.bar` under new message ids, and
its item put in the first free place of each of Sora's starting ability lists (`plrp`). Attacks of one mod that
name the same ability share it. **Plan:** element names,
animation speed, the height and angle bands, an ability given at a level or by a bonus instead of from the start,
and abilities that are not an attack's lock (stat boosts).

When the mod loads, the kit turns each recipe into the same kind of changes an OpenKH mod makes (`data::mod_files::Change`):
new rows in `ptya`, `atkp` and `item`, new messages, and new slots in the body's and the weapon's motion sets. It picks
ids that are free in the installed game, the same way every time, so a recipe never names one.

`"like"` copies every field of an existing row first; a recipe then changes only what it names. That keeps recipes
short and makes a wrong value hard to write.

## Animation

Built: `"speed"` on an attack recipe, and `kh2create list animations`.

A motion's curves are keyed in key-time units, sixtieths of a second, and the rewrite samples a pose at the tick
itself (`source/main/src/test_room/clip_poses.rs`); the frame window in the motion's header only gives the clip's
length. So an animation's speed is in its key times, not in a rate field. The kit retimes the copy it makes
(`data::creations::retime_motion`): every key time is divided by the speed, every tangent (a slope per unit of key
time) is multiplied by it, and the window's first, last and return frames are divided. The curve values at time
`t / speed` are then the original's at `t`. The triggers of the body's and the weapon's slots (hit windows, combo
windows, the frames Sora can act again) count in the same sixtieths and are divided too. A motion stored frame by
frame (a "raw" motion) has no key times, and the kit refuses to change its speed.

**Plan:** joining two animations into one, cutting a piece out of one, and importing from a 3D program (glTF from
Blender). All three need a writer for the motion's key tables, which the kit does not have yet; importing also
needs the skeleton's bone order and rest pose matched.

## A new spell

The game's files hold six spells and its code runs six programs, one per magic type; the numbers row (`magi`) is
picked by tier, finisher and Drive form and shared by all six, each program reading its own fields. A created spell
(`create/magic/<name>.json`, reader in `source/creator/src/recipe.rs`) is:

```json
{ "name": "Dark Fire", "like": "fire", "tier": 1, "cost": 20, "power": 200, "numbers": { "duration": 60 } }
```

- a `magc` record that is a copy of the named tier's with the next magic type (6 and up), no element item (so it is
  owned as it is) and its own command;
- a command row that is a copy of that tier's command with its own id, magic type, MP cost and name message;
- a copy of each attack row the copied spell's program hits with (Fire 502; Blizzard 248; Thunder 249, 250, 251;
  Cure 708, 709; Magnet 658, 976; Reflect 573, 574, 576, 578, 667, 668, 669), with the power scaled;
- its name in every language's `sys.bar`.

Two facts have no place in the game's tables and stay in memory (`mods::created_spells`): which of the six programs
the new type runs, and its changes to the numbers row. The rewrite's spell code was given room for this
(`source/main/src/test_room/magic_room.rs`, marked as rewrite design): the Magic list shows created types after the
six, a cast of one runs its base's program with the row changed, and its volumes and heals use its own attack
rows. The six programs themselves (`source/game/player/src/magic.rs`) are untouched.

The numbers a recipe can name are the ones whose meaning the spell programs make plain: Fire's radius, height and
duration; Blizzard's turn, life, speed, radius and recoil; Thunder's ground reach, radius, column height and radius,
wait and duration; Magnet's lift, grow, hold, shrink and radius; Reflect's radius. `kh2create list spells` prints
them with the installed values.

**Plan:** a new look (its own effect file), new behaviours as data, a place on the shortcut menu and in Customize,
a spell earned through an item, Donald's spells.

## The window: `KH2 Mod Studio.exe`

Its own program beside the launcher (`source/main/src/creator_app.rs` and `creator_app/`), built by
`build-creator-tools.bat`. It was `KH2RW Creator Kit.exe` until T744 and `Mythril Workshop.exe` in T744 itself.

**It is a mod maker, not a mod manager or installer.** It makes the user's own mod projects, tests the open one in
the game and exports it as a `.kh2mod`. It does not install other people's mods, turn mods on or off, order them,
keep profiles or restore points: the game's own Mods screen turns mods on and off (docs/mods.md). The `.kh2mod`
format is unchanged.

It edits the same recipe files the command and the game read, so nothing made in it is out of reach of a text editor
or an assistant. It works offline and only for this rewrite's own mod loader, on Windows first. About says it is an
unofficial fan project, not affiliated with Square Enix or Disney.

**Art.** The Kingdom Hearts II logo in the sidebar and the title painting on the landing page are read from the
user's own install while the Studio runs (the title screen's PC pictures after `menu/us/title.2ld`: the heart and
the wordmark of picture 7 put together, picture 4's painting and picture 3's sketch with their white paper taken
out; `creator_app/art.rs`). None of it is in the repository or written to disk. Without the install the sidebar says
"KH2 MOD STUDIO" in plain letters and the landing page keeps its drawn night sky.

### The layout (after a game-making studio)

- **Ribbon** along the top: tabs **Home**, **Model**, **Test**, **View** and **Plugins**, each with groups of
  buttons. Every button does something real; a button that cannot act now (Redo with nothing to redo, Stop with no
  game) is gray. Ideas with no meaning here (terrain, collisions, team test) are left out.
  - Home: Project (New, Open, Files), Edit (Undo, Redo, History, Duplicate, Delete the selected part), Insert
    (Attack, Spell, Item, Text), Test (Play, Stop), Package (Export), Settings (Game Settings).
  - Model: Weapons (Change item, All items), Movesets (New attack, Attacks, Animations), Characters (Sora & party,
    Models, Enemies: "coming later" pages), Import (Import 3D: "coming later").
  - Test: Play (in the test room), From title, Stop, Reload (changes: the game reads mods only as it starts, so it
    restarts), Check (every part of the project against the recipe rules, into the Output), Output, Copy log, Game
    Settings, Find game.
  - View: Explorer, Properties, Output (show or hide each), Reset; Smaller and Larger text, Raw data, Less motion.
  - Plugins: Plugins, Tutorials, Docs, About.
- **Sidebar** on the left: the logo, Home, New Project (templates), Open Project (the Projects page), Recent
  Projects (a menu of the last eight), Plugins, Settings, About; with a project open, its parts: Overview, Attacks &
  movesets, Spells, Items & weapons, Text, Package & export.
- **Centre**: the landing page, the Projects page, the editor, the asset browser, Export, Settings, or the plain
  pages (Tutorials, Plugins, About, "coming later").
- **Explorer** (right, top): the open project (Attacks & movesets, Spells, Items & weapons, Text, each with its
  parts and a "+ New" line; Abilities, Characters, Enemies & bosses, Effects and Audio marked "later") and **Game
  assets** read from the install (attacks, animations, spells, abilities, items and weapons, text, with counts; a
  click opens the asset browser on that kind). A filter box keeps the lines with its letters.
- **Properties** (right, below): the selected part's fields with plain labels, a filter box, the help of the row
  under the cursor, and a Raw data button (the recipe's own text).
- **Output** (bottom): timestamped lines of what the Studio did, checks, problems (red) and warnings (amber), and
  everything the game says while Play runs. **All Messages** and **All Contexts** menus, a filter box, Copy and
  Clear.
- Panels close with their X and come back from View; which are shown is kept in `kh2-mod-studio.json`. Export and
  Settings are whole pages: the panels step aside for them.
- **Status bar**: whether the game was found, "Auto-saved" (it flashes once on each save), and the running game.
- **First run**: three steps: the game's folder (Steam installs found by themselves, or Browse), the launcher's own
  check that the files are the original build (the Studio never writes them), and **Make my first mod** (an attack
  template).

### Landing page

A page of its own rather than an empty editor: a hero ("Welcome to KH2 Mod Studio", "Create. Modify. Play.") over a
night sky with the install's title painting, **New Project** and **Open Project**; **Recent Projects** (the newest
with Continue); **Quick Links**: Documentation (this file), Community (the project's page named in the README),
Tutorials and Plugins.

### Projects

The user's own projects: every folder of the mods folder with a `mod.json` (dot folders left out), newest change
first, as cards with the cover (`mod.json`'s `logo`), the name, when it was last edited and how many parts it holds.
**Open**, **Duplicate** (a copy named "<name> copy" in a folder of its own), **Rename** (the name in `mod.json`; the
folder keeps its name) and **Delete** (after a question; the folder is moved to the mods folder's
`.deleted-projects/<time>/`, not erased). **New Project** offers the templates: Blank, Attack, Spell, Keyblade tweak,
Menu text; a project is named and saved at once.

### The editor

The open project in the centre: what the selected part is, its check against the game, and a live preview.

- **Before / After** (an attack's timeline with only the animation's own windows, or with your hits; an item's name
  and numbers as the game has them, or as yours; a text's old words or new ones), **Undo / Redo** (Ctrl+Z, Ctrl+Y)
  and **History** (every save of the session, newest first; a click goes back to before it).
- **Moveset editor** (attack recipes): the animation, its speed and its hits on a timeline whose bars are dragged.
- **Keyblade and item editor** (`create/items/<name>.json`): any item with numbers (Keyblades, staffs, shields,
  armor, accessories): its name, description, Strength, Magic, AP and ability. The recipe keeps the game's own
  values (`game`), so only what is set changes; Delete puts one back. The game reads it as the change an OpenKH
  `listpatch` of `item` (`Stats`) makes to `03system.bin`, and its texts as a `kh2msg` change to `msg/us/sys.bar`
  (`source/creator/src/tables.rs`, `source/main/src/mods/creator.rs`).
- **Text and menu editor** (`create/text/<name>.json`): any text of `msg/us/sys.bar` (item and ability names,
  descriptions, menu words), found by searching all of them; each keeps the game's own words beside it. English
  only: the other languages' files keep theirs.
- **Asset browser**: the game's attacks, animations, spells, abilities, items and texts, searched and previewed in
  words; "Add to project" makes a part of the open project from one.

### Play

Play (F5) starts the game in the test room (the arena with an enemy) with only the open project on, as "Test in
game" did: the project is copied to a temporary mods folder and the game is pointed at it, so the user's own
`mods.json` and other mods are not touched. From title starts it from the title the same way. A card offers Reload
changes, Stop and the Output; a game that closes on an error opens a card with its last word.

### Export

A checklist (title, description, author, cover, screenshots, tags, version and its one-line note, what it needs,
private or public) beside the mod's page as a player would see it, updating as it is typed. **Export .kh2mod** stays
gray until the list is done and says what is left; New version asks for a one-line note and raises the version. The
file goes to the mods folder's `exported` folder, as the game's own Mods screen exports. A project file that is the
game's own, unchanged, is refused: a mod holds only its maker's changes. Share links and a web page are not built;
both visibility choices export a file.

The page's fields that the game does not read (`tags`, `screenshots`, `changelog`, `dependencies`, `visibility`)
are kept in `mod.json`, which the game reads past ("Anything else in the file is ignored", docs/mods.md).

### Coming later

Each has a page saying what is missing and what works today instead: character editing, Sora and party
customization, the model viewer, Import 3D, enemy and boss configuration, abilities on their own (today an attack's
Unlock makes one), effects, and audio. **Plugins**: there is no plugin system yet, and the Plugins page says so; no
network hub.

### Look and feel

Dark charcoal panels with thin borders and small corners, one blue for Play, New Project and Export and for
selection and focus, status always as a mark and a word. Hover and switches ease in 150 to 250 ms; a save flashes
once. Motion follows Windows' animation setting, or Less motion. Sound is off by default (a chime on export).
Every place works from the keyboard: Tab and Shift+Tab move a visible focus ring, Enter or Space press, Esc leaves;
text can be made larger (90 to 130%).

What the Studio keeps besides the projects, beside `mods.json`: `kh2-mod-studio.json` (settings, the panels, the
last project; an earlier `mythril-workshop.json` is read once when there is no new file).

## The command: `kh2create`

A small program with no window (`source/creator`). `build-creator-tools.bat` builds it with the window and
leaves `kh2create.exe` beside `KH2RW Launcher.exe`; `cargo build -p creator` builds it alone:

| Command | What it does | Built |
| --- | --- | --- |
| `kh2create new <folder>` | Makes a mod folder with `mod.json`, a logo, an example attack, the schema and `CREATING.md` | yes |
| `kh2create add attack <name>`, `add spell <name>` | Writes a filled-in starter recipe | yes (`animation`: plan) |
| `kh2create check [folder]` | Reads every recipe and says what is wrong, with the file, the field and what was expected; when it finds the installed game it also builds each recipe against it | yes |
| `kh2create list attacks` | Sora's existing attacks in the order the game tries them, with their animation, hit frames, damage row and power, and the ability each needs by name | yes |
| `kh2create list animations` | Every animation of Sora's set that the Keyblade's set has too, with its length in sixtieths of a second and the attacks that play it | yes |
| `kh2create list abilities` | The game's abilities with name, kind, AP cost and help text | yes |
| `kh2create list spells` | Each of the six spells at each tier with its name, MP cost, attack rows and the numbers a new spell can change | yes (`effects`, `sounds`: plan) |
| `kh2create pack [folder]` | Writes the `.kh2mod` | yes |
| `kh2create preview [folder]` | Checks the mod, then starts the game with a copy of it as the only mod, turned on, and the abilities it creates turned on in the test rooms. Arguments after `--` go to the game, for an unattended run the command waits for | yes (straight into a test room with an enemy: plan) |

`check`, `list` and the others take `--json` and then print one JSON object, so a program can read the answer.
`check` exits with 0 when the mod is good and 1 when it is not. It finds the game through the launcher's own
settings, binds and checks it as every program of the rewrite does, and only reads it.

## Made for an AI

- `CREATING.md` in every new mod is the whole manual in one file: the recipe fields, the commands, and the loop
  "edit, `check`, `preview`". An assistant pointed at the folder needs nothing else.
- Each recipe kind has a JSON Schema in `create/schemas/`, so editors and assistants complete and validate fields.
- `check --json` gives each problem as `{file, field, problem, expected, hint}`.
- `list --json` is how an assistant finds real names instead of guessing them.
- Nothing in a mod is ever run, so an assistant cannot make a mod that harms the player's computer.

## Order of work

1. **Attacks** from recipes, reusing animations the game has. (in progress)
2. **Abilities**: the unlock items, and recipes that only change numbers (stat boosts).
3. `kh2create` with `new`, `add`, `check`, `list`, `pack`; then `preview`.
4. **Magic**: new spells on the six existing behaviours.
5. **Animation**: retiming and joining existing animations; then import from Blender (glTF), which needs a writer for
   the game's motion format.
6. New spell behaviours as data (projectile, ring, area, pull, heal, shield patterns).
7. A window over the same recipes. (built: `KH2 Mod Studio.exe`; earlier `Mythril Workshop.exe`, `KH2RW Creator Kit.exe`)

## Open questions

- Each Keyblade has its own motion set for hit timing. A new attack must be added to every one of them, so the kit
  needs the list of weapon models from the object table.
- New abilities take bits above the highest one an item row of the installed game uses. Whether the game's code
  reads any of those bits without an item row has not been checked against the executable.
- A created ability reaches the player through Sora's starting lists, so a story save made before the mod was turned
  on does not gain it. The sandbox's grant does give it.
- The kit numbers its items, bits, messages, commands and magic types from the installed game alone. An OpenKH mod
  that adds its own row under the same number would clash.
- The Magic list was seen with seven rows. How many more fit on the screen has not been tried.
- A created spell cannot be put on the shortcut menu: Customize lists the spells by their six element items.
- Animations have numbers, not names. `list animations` needs names people can use; the plan is to name them by the
  attack records that use them ("ground combo 1", "air finisher") and by number otherwise.

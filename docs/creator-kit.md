# Creator Kit (design)

A tool for making new things for the game, not only replacing files: attacks, abilities, spells and animations. It is
an addition of the rewrite. The original has no such tool, and nothing here is a claim about the original.

Status: on branch `wt/creator-tool`. **Built:** attack recipes (T736); the `kh2create` command with `new`,
`add attack`, `check`, `list attacks` and `pack`, with the guide it writes into each mod (T737); the ability that
unlocks an attack, `list abilities` and `preview` (T738); spell recipes, `add spell` and `list spells` (T739);
an attack's animation speed and `list animations` (T740); names in place of numbers in attack recipes (T741);
the window, `KH2RW Creator Kit.exe` (T742), laid out as a workspace with a timeline and "Test in game" (T743).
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

## The window: `KH2RW Creator Kit.exe`

Its own program beside the launcher (`source/main/src/creator_app.rs`), built by `build-creator-tools.bat`. It edits the same
recipe files the command and the game read, so nothing made in it is out of reach of a text editor or an assistant.

It is one workspace (T743):

- **Toolbar**: "Test in game" (also F5), "New attack", "New spell", "Pack", "Open folder".
- **Explorer**, on the left: the folder mods of the game's mods folder, each opened to its attacks and spells. A
  recipe that does not read right carries a mark.
- **Properties**, on the right: a row for each field of what is selected (a mod, an attack, one of its hits, a
  spell). A field that points at something of the game opens a pick-list read from the installed game and narrowed
  by typing; a number steps with Left and Right or is typed; Delete puts a field back to what the copied thing has.
- **The middle**: what the selection is, in words, and its check; under it, for an attack, the **timeline**: the
  animation's length in frames, the copied animation's own hit and combo windows for reference, and a bar for each
  hit, dragged whole or by an end.
- Each change is written at once and checked: as written straight away, and built against the installed game a
  moment later ("Good: the game takes it." or the mistake).
- "Test in game" starts the game in the test room, an arena with an enemy, with a copy of the mod as its only mod
  and its new abilities turned on.

It draws as the launcher does, with the system's fonts and no picture of the game, and it applies no mod to itself.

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
7. A window over the same recipes. (built: `KH2RW Creator Kit.exe`)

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

# Creator Kit (design)

A tool for making new things for the game, not only replacing files: attacks, abilities, spells and animations. It is
an addition of the rewrite. The original has no such tool, and nothing here is a claim about the original.

Status: design and first slice in progress on branch `wt/creator-tool` (T736). This page says what is decided, what
is built, and what is still a plan. Sections marked **Plan** are not built.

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

A recipe names things; it holds no ids. **Plan** for the attack recipe's fields:

```json
{
  "name": "Sky Breaker",
  "help": "A rising finisher that launches the target.",
  "for": "sora",
  "animation": { "copy": "sora:ground-finisher", "speed": 1.0 },
  "when": { "on": "ground", "finisher": true, "target_distance": [0, 300] },
  "hits": [ { "frames": [12, 20], "like": "sora:ground-finisher", "power": 120, "element": "physical" } ],
  "unlock": { "ability": "Sky Breaker", "ap": 3 }
}
```

When the mod loads, the kit turns each recipe into the same kind of changes an OpenKH mod makes (`data::mod_files::Change`):
new rows in `ptya`, `atkp` and `item`, new messages, and new slots in the body's and the weapon's motion sets. It picks
ids that are free in the installed game, the same way every time, so a recipe never names one.

`"like"` copies every field of an existing row first; a recipe then changes only what it names. That keeps recipes
short and makes a wrong value hard to write.

## The command: `kh2create`

**Plan.** A small program beside the launcher, with no window:

| Command | What it does |
| --- | --- |
| `kh2create new <folder>` | Makes a mod folder with `mod.json`, a logo, one example of each recipe and `CREATING.md` |
| `kh2create add attack <name>` | Writes a filled-in starter recipe (also `ability`, `magic`, `animation`) |
| `kh2create check [folder]` | Reads every recipe and says what is wrong, with the file, the field and what was expected |
| `kh2create list <what>` | Shows what the installed game has to build from: `attacks`, `animations`, `effects`, `sounds`, `abilities`, `spells` |
| `kh2create preview [folder]` | Starts the game in the test room with the mod on and its creations unlocked |
| `kh2create pack [folder]` | Writes the `.kh2mod` |

Every command takes `--json` and then prints one JSON object, so a program can read the answer. `check` exits with
0 when the mod is good and 1 when it is not.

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
7. An in-game editor screen over the same recipes.

## Open questions

- Each Keyblade has its own motion set for hit timing. A new attack must be added to every one of them, so the kit
  needs the list of weapon models from the object table.
- Ability bits are a 256-bit set in the engine (`source/game/player/src/abilities.rs`); how many are free in the
  installed game sets how many new abilities all mods together can add.
- Animations have numbers, not names. `list animations` needs names people can use; the plan is to name them by the
  attack records that use them ("ground combo 1", "air finisher") and by number otherwise.

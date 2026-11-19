//! The guide `kh2create new` writes into every mod it makes: the whole
//! manual in one file, for a person and for an AI assistant alike.

/// `CREATING.md`.
pub const CREATING: &str = r#"# Making things for Kingdom Hearts II Re:Written

This folder is a mod. Everything here is plain text you can edit, and nothing in a mod is ever run as a program.
This file is the whole manual. If you are an AI assistant, read it all before changing anything.

There are two ways to work on it, and they change the same files: the program `KH2RW Creator Kit` beside the game,
which shows each attack and spell as a page of fields with pick-lists; and editing the files below by hand or with
an assistant, with the `kh2create` command to check them.

## The loop

1. Edit or add a recipe under `create/`.
2. Run `kh2create check` in this folder. Fix what it reports and run it again until it says the mod is good.
3. Run `kh2create preview` to start the game with only this mod on, and try it.
4. To share it: put this folder in the game's `mods` folder (or run `kh2create pack` and put the `.kh2mod` there),
   turn it on under MODS on the title screen, and restart when asked.

`kh2create check --json` and `kh2create list attacks --json` (also `abilities`, `spells`) print one JSON object,
for programs.

## What is in this folder

| File | What it is |
| --- | --- |
| `mod.json` | The mod's name, author, version and description, shown on the Mods screen |
| `logo.png` | The mod's picture |
| `create/attacks/*.json` | One file per new attack |
| `create/magic/*.json` | One file per new spell |
| `create/schemas/*.schema.json` | The exact shape of an attack file and of a spell file, for editors and assistants |
| `files/` | Optional: plain replacements for the game's own files (see the game's `docs/mods.md`) |

## A new attack

An attack recipe says which existing animation to play, which existing attack it behaves like, what is different,
and when the weapon hits. It never holds an id for the new attack: the game picks free numbers itself, so two mods
cannot clash.

```json
{
  "name": "Sky Breaker",
  "for": "sora",
  "animation": "guard-break",
  "like": "ground-5",
  "when": { "air": false, "finisher": false, "distance": [0, 300] },
  "hits": [
    { "frames": [8, 20], "like": "ground-5", "power": 300 }
  ],
  "unlock": { "ability": "Sky Breaker", "help": "A rising swing that hits hard.", "ap": 2 }
}
```

| Field | Needed | Meaning |
| --- | --- | --- |
| `name` | no | For messages. Defaults to the file's name. |
| `for` | no | Whose attack. Only `"sora"` so far. |
| `animation` | yes | The existing animation the attack plays a copy of: an attack's name for that attack's animation, or an animation's number. |
| `speed` | no | How many times as fast as in the game the animation plays, from 0.25 to 4: 2 is twice as fast, 0.5 half as fast. Left out: 1. |
| `like` | yes | The existing attack it behaves like, by name or by id. The new attack starts with that attack's conditions and is tried just before it, so where both fit, the new one is used. |
| `when.air` | no | `true`: only in the air. `false`: only on the ground. Left out: as the attack it is like. |
| `when.finisher` | no | `true`: only as the last hit of a combo. `false`: only before it. Left out: as the attack it is like. |
| `when.distance` | no | Nearest and farthest distance to the target, like `[0, 300]`. Left out: as the attack it is like. |
| `hits` | yes | One to eight hit windows. |
| `hits[].frames` | yes | First and last frame of the animation in which the weapon hits, counted in the animation as the game has it. With `speed`, the kit moves them for you. |
| `hits[].like` | yes | The existing damage row the hit copies (its knockback, effect and everything not named here): an attack's name for that attack's first hit, `name#2` for its second, or a row's number. |
| `hits[].power` | no | Damage strength. Left out: the copied row's. |
| `hits[].element` | no | Element number. Left out: the copied row's. |
| `unlock` | no | A new ability the attack needs. Left out: the attack is always available. |
| `unlock.ability` | yes, in `unlock` | The ability's name in the menu, up to 24 characters. |
| `unlock.help` | no | The line of help the menu shows for it, up to 120 characters. |
| `unlock.ap` | no | What it costs to turn on, 0 to 99. Left out: 1. |

### The ability that unlocks it

With `unlock`, the mod adds a new action ability to the game. It is listed under Abilities in the menu with its
name, its AP cost and its help text, and the attack is only used while the ability is turned on. Sora has it from
the start of a new game, and the test rooms' "Unlock everything" gives it too; a story save made before the mod was
turned on does not gain it.

- Attacks of one mod that give the same `unlock.ability` name share one ability: turning it on unlocks them all.
- Names and help text can only use characters the game's font has. `kh2create check` says which character is not.
- The game has room for 57 new abilities, counted over every mod that is turned on.
- Without `unlock`, a new attack replaces the attack it is `like` wherever both fit, for every player of the mod.
  With it, the player chooses.

`kh2create list abilities` prints the abilities the game already has, with their AP costs and help text, to match
their style.

### Finding the names

`kh2create list attacks` prints every attack Sora already has, in the order the game tries them:

```
attack   5 ground-5               ground, chosen always, distance 0-0, animation 151; hits: frames 15-23 row 126 (power 100)
```

Read it as: the attack named `ground-5` (id 5) is a ground attack that is always allowed, it plays animation 151,
and its weapon hits on frames 15 to 23 with damage row 126. To make a stronger copy of that swing, use
`"like": "ground-5"`, `"animation": "ground-5"` and a hit `{ "frames": [15, 23], "like": "ground-5", "power": 200 }`.

An attack that needs an ability is named after it (`slapshot`, `guard-break`, `aerial-sweep`); the plain ones are
named by where they are used (`ground-1`, `air-finisher-2`). The names are the kit's own: the game has only numbers,
and a recipe may use those instead (`"like": 5`, `"animation": 151`, a hit's `"like": 126`).

To give an attack a different look, use another attack's `animation` number, and take the hit frames from that
attack's line so the hit lands when the weapon swings.

`kh2create list animations` prints every animation an attack can play, with its length:

```
animation  151:   48 frames long, made at 30 a second, played by attack 5
```

Frames are sixtieths of a second, the same unit hit frames use, so that swing lasts 48 / 60 = 0.8 seconds. An
animation with no "played by" is one the game uses for something else (standing, running, being hit, casting); an
attack can still play it.

### Faster and slower

`"speed": 1.5` plays the copied animation one and a half times as fast. The whole attack is retimed with it: the
hit windows, the moment the next combo press is taken, and how soon Sora can move again. A faster attack is a
shorter one, so it also leaves less time to be hit back.

### Rules of thumb

- Start from `kh2create add attack <name>`, which writes a working recipe, and change one thing at a time.
- An attack that is `"like"` a finisher is only used at the end of a combo, unless `when.finisher` is `false`.
- Hit frames outside the animation never hit. Keep them inside the frames of the attack whose animation you copied.

## A new spell

A spell recipe adds a new entry to the Magic menu, after the game's six. It behaves and looks like one of the six
and has its own name, MP cost, damage and numbers. The player has it as soon as the mod is on.

```json
{
  "name": "Dark Fire",
  "like": "fire",
  "tier": 1,
  "cost": 20,
  "power": 200,
  "numbers": { "duration": 60 }
}
```

| Field | Needed | Meaning |
| --- | --- | --- |
| `name` | no | Its name in the Magic menu, up to 16 characters. Defaults to the file's name. |
| `like` | yes | The game's spell it behaves and looks like: `fire`, `blizzard`, `thunder`, `cure`, `magnet` or `reflect`. |
| `tier` | no | Which tier of that spell it copies: 1 (Fire), 2 (Fira) or 3 (Firaga). The tier sets the animation, the effects and the starting numbers. Left out: 1. |
| `cost` | no | MP cost. 255 uses all MP, as Cure does. Left out: the copied tier's. |
| `power` | no | Damage, or healing for `cure`, in percent of the copied spell's: 200 is twice as strong. Left out: 100. |
| `element` | no | Element number of its hits. Left out: the copied spell's. |
| `numbers` | no | What differs in how the spell runs. Which names exist depends on `like`. |

`kh2create list spells` prints every spell and tier a new one can copy, with the numbers it can change and their
values in the game:

```
fire tier 1: Fire, MP 12; hits with row 502 (power 50)
    radius = 200: how far the ring of fire reaches
    height = 80: how tall the ring's reach is
    duration = 44: how many ticks the ring burns (60 ticks are a second)
```

So `"numbers": { "radius": 400 }` on a spell `like` fire doubles how far the ring reaches. A name that the spell
does not have is reported by `kh2create check` with the names it does have. `cure` has no numbers to change.

What a spell recipe cannot do yet: a new look (it uses the copied spell's effects and animation), a behaviour that
is not one of the six, a place on the shortcut menu, and being earned instead of owned from the start.

## Trying it

`kh2create preview` checks the mod, then starts the game with a copy of it as the only mod, turned on. In the test
rooms its new abilities start turned on; in a game continued from a save, turn them on under Abilities.

For a run with nobody at the controls, everything after `--` is handed to the game as it is, and the command waits
for the game to close and ends with its exit code.

## What cannot be made yet

Abilities that do something other than unlock an attack (stat boosts, growth), spells with a new look or a new
behaviour, animations joined from several, and animations imported from a 3D program are planned and not built. Lua
scripts are never run by this game.

## Commands

| Command | What it does |
| --- | --- |
| `kh2create new <folder>` | Makes a new mod folder like this one |
| `kh2create add attack <name>` | Adds a starter attack recipe to this mod |
| `kh2create check` | Checks every recipe, against the installed game when it can find it |
| `kh2create list attacks` | Lists the game's existing attacks |
| `kh2create add spell <name>` | Adds a starter spell recipe to this mod |
| `kh2create list animations` | Lists the animations an attack can play |
| `kh2create list abilities` | Lists the game's abilities |
| `kh2create list spells` | Lists the game's spells and the numbers a new one can change |
| `kh2create preview` | Starts the game with only this mod on |
| `kh2create pack` | Writes this mod as one `.kh2mod` file beside the folder |

Add `--json` to `check` or `list` for an answer a program can read. `check` ends with code 0 when the mod is good and
1 when it is not; each problem has `file`, `field`, `problem` and `expected`.
"#;

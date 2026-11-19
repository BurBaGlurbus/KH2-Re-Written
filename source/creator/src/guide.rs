//! The guide `kh2create new` writes into every mod it makes: the whole
//! manual in one file, for a person and for an AI assistant alike.

/// `CREATING.md`.
pub const CREATING: &str = r#"# Making things for Kingdom Hearts II Re:Written

This folder is a mod. Everything here is plain text you can edit, and nothing in a mod is ever run as a program.
This file is the whole manual. If you are an AI assistant, read it all before changing anything.

## The loop

1. Edit or add a recipe under `create/`.
2. Run `kh2create check` in this folder. Fix what it reports and run it again until it says the mod is good.
3. Put this folder in the game's `mods` folder (or run `kh2create pack` and put the `.kh2mod` there), turn it on
   under MODS on the title screen, and restart when asked.

`kh2create check --json` and `kh2create list attacks --json` print one JSON object, for programs.

## What is in this folder

| File | What it is |
| --- | --- |
| `mod.json` | The mod's name, author, version and description, shown on the Mods screen |
| `logo.png` | The mod's picture |
| `create/attacks/*.json` | One file per new attack |
| `create/schemas/attack.schema.json` | The exact shape of an attack file, for editors and assistants |
| `files/` | Optional: plain replacements for the game's own files (see the game's `docs/mods.md`) |

## A new attack

An attack recipe says which existing animation to play, which existing attack it behaves like, what is different,
and when the weapon hits. It never holds an id for the new attack: the game picks free numbers itself, so two mods
cannot clash.

```json
{
  "name": "Sky Breaker",
  "for": "sora",
  "animation": 165,
  "like": 5,
  "when": { "air": false, "finisher": false, "distance": [0, 300] },
  "hits": [
    { "frames": [8, 20], "like": 126, "power": 300 }
  ]
}
```

| Field | Needed | Meaning |
| --- | --- | --- |
| `name` | no | For messages. Defaults to the file's name. |
| `for` | no | Whose attack. Only `"sora"` so far. |
| `animation` | yes | The number of the existing animation the attack plays a copy of. |
| `like` | yes | The id of the existing attack it behaves like. The new attack starts with that attack's conditions and is tried just before it, so where both fit, the new one is used. |
| `when.air` | no | `true`: only in the air. `false`: only on the ground. Left out: as the attack it is like. |
| `when.finisher` | no | `true`: only as the last hit of a combo. `false`: only before it. Left out: as the attack it is like. |
| `when.distance` | no | Nearest and farthest distance to the target, like `[0, 300]`. Left out: as the attack it is like. |
| `hits` | yes | One to eight hit windows. |
| `hits[].frames` | yes | First and last frame of the animation in which the weapon hits. |
| `hits[].like` | yes | The existing damage row the hit copies: its knockback, effect and everything not named here. |
| `hits[].power` | no | Damage strength. Left out: the copied row's. |
| `hits[].element` | no | Element number. Left out: the copied row's. |

### Finding the numbers

`kh2create list attacks` prints every attack Sora already has, in the order the game tries them:

```
attack   5: ground, chosen always, distance 0-0, animation 151; hits: frames 15-23 row 126 (power 100)
```

Read it as: attack id 5 is a ground attack that is always allowed, it plays animation 151, and its weapon hits on
frames 15 to 23 with damage row 126. To make a stronger copy of that swing, use `"like": 5`, `"animation": 151` and a
hit `{ "frames": [15, 23], "like": 126, "power": 200 }`.

To give an attack a different look, use another attack's `animation` number, and take the hit frames from that
attack's line so the hit lands when the weapon swings.

### Rules of thumb

- Start from `kh2create add attack <name>`, which writes a working recipe, and change one thing at a time.
- An attack that is `"like"` a finisher is only used at the end of a combo, unless `when.finisher` is `false`.
- Hit frames outside the animation never hit. Keep them inside the frames of the attack whose animation you copied.

## What cannot be made yet

New abilities, new spells and imported animations are planned and not built. Lua scripts are never run by this game.

## Commands

| Command | What it does |
| --- | --- |
| `kh2create new <folder>` | Makes a new mod folder like this one |
| `kh2create add attack <name>` | Adds a starter attack recipe to this mod |
| `kh2create check` | Checks every recipe, against the installed game when it can find it |
| `kh2create list attacks` | Lists the game's existing attacks |
| `kh2create pack` | Writes this mod as one `.kh2mod` file beside the folder |

Add `--json` to `check` or `list` for an answer a program can read. `check` ends with code 0 when the mod is good and
1 when it is not; each problem has `file`, `field`, `problem` and `expected`.
"#;

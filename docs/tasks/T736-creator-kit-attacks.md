# T736 — Creator Kit, first slice: a new attack from one recipe file

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. burba asked in the project thread: "I want to make the first in depth and detailed creator
tool, and that is adding new attacks, magic and abilities, animation. I want it to be user friendly and easy to use
and easy to attach an Ai too so they can code it easy". Gate: none advanced. The kit is rewrite design: it adds to the
game through a mod the player turns on, and changes no rule of the original. Prerequisites: T729-T735 (the mod
system and its table writers). Build identity: branch `wt/creator-tool` cut from `wt/openkh-mods` `36eaf619`,
package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read only.

The design, what is decided and what is still a plan: `docs/creator-kit.md`. Three choices were put to burba (files
and a command-line tool before an in-game editor; reusing animations before importing new ones; spells on the six
existing behaviours before new behaviours); the work follows the first of each until they answer.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`dump-mset`: the installed `obj/P_EX100.mset` and
`obj/W_EX010.mset` by the `file_dump` example; `mods-create/sky-test`; `growth-base.jsonl`, `create-1.jsonl`).

## What was found

Read from the rewrite's code and the installed files: Sora's attack set is 37 `ptya` records (set 1), scanned in
order, the first that fits winning; a motion number is four slots of a motion set, 839 slots in both Sora's and the
Keyblade's sets (so the next free motion number is 210); the Keyblade's slot holds the hit windows (range trigger
10: start, end, `[attack row, shape]`); the highest attack row id is 2065.

## Changes

- `source/data/src/creations.rs` (new): `AttackCreation`, `Set`. Numbers for every creation are picked once from
  the installed files (the next motion number, the next attack row ids, a free record id in the set). `apply` adds
  to `00battle.bin` the damage rows (copies of the rows a hit is modelled on, with its power and element) and the
  `ptya` record (a copy of the one it is modelled on, placed ahead of it, with the new motion, no ability and the
  recipe's flags and distance band); to the body's motion set a copy of the animation under the new number; to the
  weapon's the same with its hit windows replaced by the recipe's.
- `source/data/src/motion_trigger.rs`: `write`.
- `source/data/src/mod_files.rs`: `Change::Creations`.
- `source/main/src/mods/creator.rs` (new): `create/attacks/*.json` read and checked; a recipe with a mistake is left
  out with the reason. `source/main/src/mods.rs`: a mod's creations, all enabled mods' numbered together.
- `docs/creator-kit.md`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (a recipe built on synthetic game files: numbers, the damage row, the record's place and fields, the weapon's hit window, the body's copy; a bad recipe left out) | PASS (1 test) |
| A test mod with one recipe in the game's level-up tour: Sora's swing is record 60 playing motion 210 where the plain run has record 5 and motion 151; the hit is attack row 2066 for 70 damage where the plain run's first hit is row 128 for 5; the tour ends normally (`create-1.jsonl` against `growth-base.jsonl`) | PASS |
| The new animation looked at on screen | NOT RUN |
| A mod with several creations, or two mods' creations together, in the game | NOT RUN (numbering is covered only by reading the code) |
| A person at the controls | NOT RUN |

## Uncertainty

- Only Sora, the Kingdom Key's motion set and the test room. How the game picks another Keyblade's motion set was
  not traced; a created attack may have no hit window with another weapon.
- The numbers are taken after the installed game's highest. An OpenKH mod that adds rows with the same ids would
  clash; nothing checks for that yet.
- A motion set gets a fresh layout when a slot is added (every payload at a 16-byte boundary in table order). The
  rewrite reads it; nothing else was tried.
- The record a creation is modelled on decides its kind and bands. Recipes cannot yet set the height band, the
  angle band or the hop.

Next: the `kh2create` command (`new`, `add`, `check`, `list`, `pack`), `CREATING.md`, then the ability that unlocks
an attack.

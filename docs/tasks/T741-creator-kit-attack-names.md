# T741 — Creator Kit: names in place of numbers in attack recipes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Sixth part of burba's creator tool ("user friendly and easy to use and easy to attach an
Ai"). Gate: none advanced; rewrite design. Prerequisites: T736 to T740. Build identity: branch `wt/creator-tool` at
`e77820ce`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`kit-names\mods\sky`: the test mod; `names-run` and
its `.jsonl` log; `kit-starter`: a mod made by `new` and checked).

## Changes

- `data::creations`: `Pointer` (a number or a name) for an attack creation's `animation`, `like_record` and each
  hit's `like`; `attack_table` (a character's attacks with their weapon's hit windows, moved here from the command
  so the game and the command read them with one routine), `message_texts`, `ability_names`, `attack_names`;
  `resolve` turns a creation's pointers into numbers when the set is numbered, reading the tables only when a name
  is used; the numbers it finds are kept with the creation's other numbers and `apply` works from those.
- The names are the kit's own (the game has only numbers): an attack that needs an ability is named after it
  (`slapshot`, `guard-break`); the others by where they are used and their place among those (`ground-1`,
  `air-finisher-2`); a name used before gets `-2`, `-3`. A hit's `like` takes an attack's name for its first hit and
  `name#2` for its second.
- `source/creator`: the recipe reader takes a number or a name in the three fields; the schema; the starter recipe
  and the guide use names; `kh2create list attacks` prints each attack's name (and gives it in `--json`).

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (its recipes use numbers; they take the same path as before) | PASS (1 test) |
| `kh2create list attacks`: 37 attacks, each with a name | PASS |
| A recipe written with names only (`guard-break`, `ground-5`): `check` good; in the level-up tour it gives what the same recipe in numbers gave (record 60, motion 210, hit row 2066 for 70 at tick 420) | PASS |
| A misspelt name, and `explosion#3` (an attack with no hit of its own): each reported with the name and where to look, exit 1 | PASS |
| `kh2create new`, then `check` on the fresh mod, whose starter recipe uses names | PASS |
| A synthetic test of a recipe with names | NOT RUN (the project keeps the suite to one or two tests) |
| Names in a language other than English (the names come from the English messages whatever the game's language) | NOT RUN |

## Uncertainty

- Two records of Sora's set share id 36; `"like": 36` means the first, and the names tell them apart
  (`aerial-spiral`, `aerial-spiral-2`).
- The first four records of the set are flagged as ground attacks but play aerial animations, so two of them are
  named `ground-1` and `ground-2`. The names follow the table's flag as the rewrite reads it.
- A mod update of the game that changes an ability's English name would change an attack's name.

Next: joining and importing animations (a writer for the motion's key tables); spells with their own effects.

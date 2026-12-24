# T737 — Creator Kit: the `kh2create` command and the guide for people and AI

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Second part of burba's creator tool ("user friendly and easy to use and easy to attach an
Ai too so they can code it easy"). Gate: none advanced; rewrite design. Prerequisites: T736. Build identity: branch
`wt/creator-tool` at `5c98abe9`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM,
read only (bound and verified through the launcher's settings by the command).

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\kit-try\` (the mod the command made, its packed
`.kh2mod`), `create-2.jsonl`.

## Changes

- `source/creator` (new package, no game engine in it): `recipe` (the attack recipe's reader, moved here so the
  game and the command read recipes with the same code; each mistake is a `Problem` with field, problem and what was
  expected; the starter recipe; the JSON Schema), `guide` (`CREATING.md`, the whole manual in one file), `game` (the
  installed game found through `launcher.json`, bound and verified; Sora's attacks with their hit windows and
  powers), and the `kh2create` program: `new`, `add attack`, `check`, `list attacks`, `pack`, each with `--json`.
- `check` reads every recipe and, when the game is found, builds each one against the installed files with
  `data::creations`, so a number the game does not have is reported before the mod is ever loaded.
- `source/main/src/mods/creator.rs`: reads recipes through `creator::recipe`.
- `Cargo.toml`, `Cargo.lock` (the new workspace member; no new outside dependency), `.gitignore`,
  `docs/creator-kit.md`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (unchanged test, now through `creator::recipe`) | PASS (1 test) |
| `kh2create new`: the folder has `mod.json`, `logo.png`, `CREATING.md`, the schema and an example attack | PASS |
| `kh2create check` on that mod with two bad recipes added: both named with field, problem and expected, one of them ("the game has no attack row 60000") found only by building against the installed game; exit code 1; `--json` gives the same as one object; 0.8 s | PASS |
| `kh2create list attacks`: Sora's 37 attacks with animation, hit frames, rows and powers, also as JSON | PASS |
| After fixing the recipes: `check` says the mod is good, exit code 0; `pack` writes a `.kh2mod` of 5 files | PASS |
| That `.kh2mod` in the game's level-up tour: the created attack is chosen (record 60, motion 210) | PASS |
| An AI assistant given only the mod folder making a working attack | NOT RUN |
| The command on a PC whose game folder the launcher has not found yet, on Linux, and from a packaged build | NOT RUN |

## Uncertainty

- `list` covers Sora's attacks only. Effects, sounds, abilities and spells cannot be listed yet, so a recipe's hit
  can only copy rows found through existing attacks.
- The command is built by `cargo build -p creator`; it is not yet copied beside the launcher by `build.bat`.

Next: the ability that unlocks an attack (an item row, its name and help text), then `preview`.

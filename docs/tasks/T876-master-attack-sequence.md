# T876 — Mythril Studio: Master Attack Sequence, a created attack's place in a combo

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T876 |
| **Gate** | none (Creator Kit / Mythril Studio, rewrite design); no gate advanced |
| **Owner** | Claude (Mythril Studio thread, 2026-11-26), for burba |
| **Prerequisites** | T755 (variants and gates), T766 (Mythril Studio's own repository) |
| **Build/source identity** | Steam KH2FM, the owner's install as the launcher settings find it; rewrite working tree on local `main` after 291dd1cd (uncommitted); Mythril Studio working tree after 3477e93 (uncommitted) |

## What

burba asked for a per-attack "Master Attack Sequence": which attacks an attack may be played after or alongside, which it may not be played with, conflicts with abilities, and whether it is a Finishing Plus finisher and which one.

- `creator::recipe`: an attack recipe's `sequence` block (`opens`, `after`, `not_after`, `with`, `not_with`, `finish`, `items`, `conflicts`), in `ATTACK_SCHEMA`; `finish` makes the attack a finisher, and is a mistake with `when.finisher` false.
- `data::creations`: `Sequence` on `AttackCreation`; `Numbers::sequence` names resolved to record ids once every created attack is numbered (another created attack by its name, all of its variants; else the game's `attack_names`).
- Switched on (`sequence.on`, the owner's ask: MAS overrides the game's default system when on), nothing set is the game's own rules (the owner: the default MAS is the game's default); restrictions add to the game's gates, and once `after` or `with` names an attack (`Sequence::places`) it takes over: `ptya::select` tries it first and `allowed` asks `Sequence::holds` in place of `limit_reached` / `finisher_allowed`, the record's bands and kind not asked. Off, nothing of it is used.
- `player::ptya`: `Sequence::holds`, tested in `allowed` with the combo count the press made (`Combo::step` 1 is a fresh combo with nothing before it; `Combo::finish` 1 the combo's finisher, 2 the first Finishing Plus's); `State::sequences` and `State::history`; `Player::combo_records` kept in `execute`.
- `main`: `mods::CreatedMove::{sequence, items}`; `move_runner::gate` gives the player the sequences and holds back an attack none of whose `items` is worn (`SoraRecord::equipment`).
- Mythril Studio: `studio/src/builder/sequence.rs`, a window that floats over the Ability Builder and moves by its title bar (View > Master Attack Sequence; a settings-panel row); `kh2create::kit::with_named` so a recipe naming another of the mod's attacks checks alone. Studio fix for the game's `audio::Clip::bus`.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p player --lib` (`a_sequence_asks_what_came_before_and_the_finisher_step`) | PASS |
| `cargo test -p creator --lib` (`an_attack_sequence_reads`) | PASS |
| `cargo clippy -p player -p creator -p data -p main --all-targets --locked -- -D warnings` | PASS |
| Studio: `cargo clippy -p studio -p kh2create --all-targets -- -D warnings`, `cargo test -p studio --lib sequence`, `cargo test -p kh2create` | PASS |
| `kh2create check` on a scratch mod naming another created attack; a wrong name reported at `sequence.not_with` | PASS |
| The window opened, its chips and drag by the title bar written to the recipe (scripted Studio, screenshots in the thread) | PASS |
| `tools\Build-Launcher.ps1 -Skate3` | PASS |
| A combo played by hand in the test room with a sequenced attack | NOT RUN |

## Uncertainty

Design defaults not confirmed by the owner: "alongside" is anywhere earlier in the same combo; ability conflicts turn the attack off while equipped; an item cannot own a Finishing Plus step (the game only counts Finishing Plus), so `items` only requires one worn.

## Verdict

PASS for the slice; not played by hand.

## Next

The owner plays a sequenced finisher with one and two Finishing Plus; decide whether an item should own a fixed step.

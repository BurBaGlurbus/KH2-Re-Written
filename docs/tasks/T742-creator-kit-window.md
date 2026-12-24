# T742 — Creator Kit: its own program with a window

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. burba: "the creator kit should be its own executable". Read as: a program a person opens,
not only the command-line `kh2create` (which was already a separate program). Gate: none advanced; rewrite design.
Prerequisites: T736 to T741. Build identity: branch `wt/creator-tool` at `f1dad3a8`, package 0.1.2, Rust 1.99.0,
development profile. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\kit-app\` and `kit-app2\` (the mods the program made,
`shots`, `shots2`, `shots3`: its pages as pictures, `sheet2.png`, `run*.err`).

## Changes

- `source/main/src/creator_app.rs` and `creator_app/pages.rs`: the window. Pages as rows: the folder mods of the
  game's mods folder and "New mod"; a mod (its name, author and description, its attacks and spells, "Try it in the
  game", "Pack into one file", "Open the folder"); an attack (name, animation, the attack it behaves like, speed,
  air, finisher, target distances, its hits, the ability it needs); a hit; a spell (name, the spell it copies, MP
  cost, power, the numbers of how it runs); and pick-lists read from the installed game (attacks, animations, hits,
  spells), narrowed by typing. Keyboard and mouse. Every change is written to the recipe file at once, checked as
  written at once, and built against the game by a worker thread; the result is the line under the rows. It draws
  with the launcher's own painter (system fonts, no game picture) and adds no library.
- `source/main/src/bin/creator_kit.rs`: the program, `KH2RWCreatorKit`, a window of its own through
  `host::run_prepared` (no mod is applied in it, so its lists are the installed game's).
- `source/creator/src/kit.rs`: what the command did with a mod folder (`new`, `add`, `check`, `pack`, `preview`),
  moved out of the command into the library so the window and the command do the same things; `recipe_problem`.
- Recipes the window writes keep the guide's key order, short blocks on one line (`pages::written`).
- `build-creator-tools.bat` (burba, the same evening: "it should be its own bat") runs
  `tools/Build-CreatorTools.ps1`: it builds the window and the command, without the Skate 3 feature, and leaves
  `KH2RW Creator Kit.exe` and `kh2create.exe` in the folder `build.bat` puts the launcher in. `build.bat` builds
  the launcher only again, and leaves those two programs alone when it clears the folder.
- `KH2RW_CREATOR_KEYS` plays keys by itself behind the owner's windows (with `shot:<file>` for pictures) and
  closes; the owner's own keys and mouse are left out meanwhile.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (unchanged by this task) | PASS (1 test) |
| The program by itself, scripted: "New mod" typed, a new attack named, its speed, air, distance, hit frames (stepped and typed), the hit's copy picked from a searched list, its power cleared, an ability turned on and renamed, a new spell made like Blizzara with its cost, power and a number changed, the mod packed | PASS: the files hold those values and `kh2create check` says the mod is good |
| Pictures of the mods page, a mod, an attack, a hit, a pick-list and its search, a spell: read and looked at | PASS |
| `build-creator-tools.bat -Debug`: the output folder gains `KH2RW Creator Kit.exe` and `kh2create.exe`; the renamed program runs; `tools\Build-Launcher.ps1 -Debug` after it leaves both in place | PASS |
| A person at the keyboard and mouse; "Try it in the game" and "Open the folder" pressed; a mistake's line shown for a wrong recipe; the page when the game is not found | NOT RUN |
| `build-creator-tools.bat` and `build.bat` without `-Debug` (the release builds), Linux | NOT RUN |

## Uncertainty

- The window shows folder mods only; a packed `.kh2mod` is not opened for editing.
- A recipe's `element` and anything else the pages have no row for is kept in the file but cannot be changed here.
- The program links the whole engine library to draw as the launcher does, so it is as large as the launcher.

Next: importing animations (waits on burba's go-ahead); the mouse wheel and long lists tried by hand.

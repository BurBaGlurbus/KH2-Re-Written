# T743 — Creator Kit: a workspace with an explorer, properties, a timeline and "Test in game"

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. burba: "i want the creator tools to look visually appealing like how roblox studio has it
layed out, and in game quick tests, user friendly, maybe like a timeline video ediitor? soemthing similar". Gate:
none advanced; rewrite design. Prerequisites: T742. Build identity: branch `wt/creator-tool` at `0789e0bf`, package
0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\kit-app\` (`studio` and `final`: the workspace as
pictures; `test-run2` with its `.jsonl` log and `.err`: the game the window started; `mods\my-test-mod`: the files
it changed).

## Changes

- `source/main/src/creator_app.rs`: the window is one workspace in place of pages. A toolbar ("Test in game", "New
  attack", "New spell", "Pack", "Open folder", and whether the game was found); the explorer on the left (each mod
  of the mods folder, opened to its attacks and spells, a mark on a recipe that does not read right); the selected
  thing's properties on the right, with the help for the row under the cursor; in the middle what the selection is
  in words with its check; a status line. Pick-lists and the name of a new thing open over it. Mouse (hover, click,
  wheel, right button to go back) and keyboard.
- The timeline (an attack selected): a ruler in frames, the animation's own length, for reference the copied
  animation's own hit windows and the windows in which the next combo press is taken and Sora can act again, and a
  bar for each hit of the recipe. A hit's bar is dragged whole or by an end; letting go writes its frames. A click
  on it selects the hit, whose properties then show.
- "Test in game" (also F5): checks the mod, then starts the game in the test room (the arena with an enemy, set up
  as the launcher sets up its own tests: `install::quick_check`, `made_config`) with a copy of the mod as its only
  mod and its new abilities turned on; where no test room can be set up it starts the game from its title and says
  why. Pressed while a test runs, it closes it.
- `source/main/src/creator_app/draw.rs`: the drawing, flat panels with the launcher's painter. `pages.rs`: the
  properties' rows, the selection's summary.
- `source/creator`: `kit::start_game` (the game started without waiting), `game::settings_folder`, and each
  animation's reference windows (`AnimationInfo::hits`, `combo`, `free`).
- A scripted run (`KH2RW_CREATOR_KEYS`, now with `click:x;y`, `drag:x;y;x;y` and `f5`) never opens a game window:
  it starts the game only with `KH2RW_CREATOR_TEST_FLAGS` (the game's own arguments for a run with nobody there).

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (unchanged by this task) | PASS (1 test) |
| Scripted: an attack picked in the explorer; its hit's bar dragged by its middle, then by its right end: the file's frames go from 17-26 to 22-36, as the distances dragged give | PASS |
| Scripted: "New attack" on the toolbar, a name typed: the recipe file is made and selected | PASS |
| Scripted: F5 with the game run as an unattended tour: the game starts in the test room with only that mod on ("Mods on: My Test Mod") and uses its two created attacks (records 60 and 61) | PASS |
| Pictures of the workspace with a mod, an attack, a hit, a spell, a pick-list and its search: looked at | PASS |
| A person at the mouse and keyboard; "Test in game" as a window a person plays in; "Stop the test"; the wheel; a mod with many creations; a window that is not 16:9 | NOT RUN |
| `build-creator-tools.bat` without `-Debug`, Linux | NOT RUN |

One scripted run, before the rule above was in, pressed "Test in game" by a misplaced click and opened the game as
a real window on the owner's screen for some minutes; it was closed by stopping that run.

## Uncertainty

- The reference tracks come from the triggers of Sora's own motion set (range triggers 11, and 0, 1, 2) and the
  Keyblade's (10); their meaning is the rewrite's reading of them.
- There is no picture of the character: the timeline shows when things happen, not the pose. A viewport that plays
  the animation is the next step, and a large one.
- The workspace is drawn for a 16:9 window; on another shape it keeps that picture with bars beside it.

Next: a viewport that plays the attack's animation over the timeline, with a playhead.

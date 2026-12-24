# T1076: a code mod's files asked for as the game starts

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1076 |
| **Gate** | none (modding kit and launcher; no gameplay gate moves) |
| **Owner** | Claude, for burba (project thread, 2026-11-29) |
| **Prerequisites** | T1064 (code mods and their `needs`), T435/T725 (the launcher's quick start on the 1.5+2.5 menus, and its old Skate 3 step removed in T767) |
| **Build / source identity** | branch `claude/project-thread-1m2yyv` from local main `8a4ab14b`; the selected KH2FM source validated by the launcher's folder check as always. |

## Why

burba: when a mod is turned on, the player should not go to the Mods screen and press
Right to choose its files. The game asks to restart, and as it starts again it asks for
the Skate 3 disc image (Locate or Skip), then the MW2 folder (Locate or Skip), on the
1.5+2.5 menu, as the quick start's Skate 3 step did before Skate 3 left the main repo.

## What

- `source/main/src/mods.rs`: `State.skipped` (mod id -> need ids skipped), `choose`,
  `skip`, `chosen`, `skipped`; `ModNeed`, `mod_needs`, `current_needs`, `answer_need`.
  When the launcher is the first part (and the run is not unattended), the code mods are
  held back at the start (`apply_at_start(_, launcher)`) and started by
  `start_code_mods` once every need is chosen or skipped (`code_mods_wait`). Other first
  parts (a room run, the tests) start them at once, as before.
- `source/main/src/host.rs`: passes whether the first part is the launcher.
- `source/main/src/launcher.rs`: `Screen::AskNeed` (one question per need not answered
  yet, before the tests list, preloading or the title: Locate / Skip, the mod's `why` as
  the description; Esc skips), `Screen::BrowseNeed` (the in-window browser where there
  is no File Explorer picker: folders, files for a file need, "Use this folder" for a
  folder need), File Explorer's picker (`folder_dialog::open` / `open_file_named`), a
  file dropped on the question as the answer, and one Settings row per need of an
  enabled code mod (the title without its bracket, SET / OFF, the mod and state in the
  description) that chooses it again.
- `source/main/src/launcher/menu_screens.rs`: the question in the quick start's window
  (band "MOD FILES", the need's title as the step, the mod's name leading the
  description so a long mod name is not cut); a Settings row's label stops short of its
  tag.
- `source/main/src/mods/screen.rs`: Right no longer picks a file; a need reads "the game
  asks for it when it starts" or "skipped"; turning on a mod whose files are not chosen
  says to restart, and the restart question says the game will ask for the files.
- `docs/modding`: tutorial, testing, api-reference, code-mods-design, MOD-TERMS,
  cookbook; FOR-AI regenerated.

## Checks

- `cargo fmt --all`, then `cargo clippy -p main --locked -- -D warnings`: PASS (only
  `main` changed; `--all-targets` and the whole workspace NOT RUN).
- `cargo build --release -p main --locked`: PASS.
- `cargo test -p main -p code_mods --locked`: PASS (12 + 3; no new test).
- Launcher runs with a synthetic `mods.json` (the Skate 3 Riding mod on, no needs
  answered), `KH2RW_LAUNCHER_SHOT` captures (private, outside the checkout):
  - first screen: "MOD FILES", "Skate 3 Riding: Skate 3 Xbox 360 disc image (.iso)",
    Locate / Skip, the mod's reason below: PASS;
  - Down, Enter (Skip): `mods.json` gains `skipped: [skate3]`, the MW2 question shows:
    PASS;
  - Esc on the MW2 question: both skipped, then "Code mods starting: Skate 3 Riding."
    after the questions, the title loads, the mod runs: PASS;
  - `KH2RW_SETTINGS`: the two rows with OFF and "Skipped" in the description: PASS.
- Locate with File Explorer's picker, the in-window browser, a dropped file, the Settings
  row's change, and the Mods screen's restart question with the new text: NOT RUN (the
  picker and the in-game Mods screen were not driven unattended).
- `cargo test --locked` for the whole workspace and the 180-frame smoke: NOT RUN.

## Uncertainty

- The need spec has no file kinds, so the file picker lists all files (a Skate 3 ISO is
  not filtered for).
- A mod turned on while the game runs is asked for at the next start; the game does not
  restart by itself (the Mods screen's restart question does it, except on Android).

## Verdict

PASS for the startup questions and Settings rows as run; the picker paths are NOT RUN.

## Next

burba to try Locate with File Explorer on both questions.

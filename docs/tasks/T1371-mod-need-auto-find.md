# T1371 — A code mod's files found in the Steam install; a title row asks for a missing one

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1371 |
| **Gate** | none moved (mod hooks and the launcher's search for files; no game rule changes) |
| **Owner** | Claude (project thread; the owner's ask, 2026-12-17: when the mod starts it finds everything it needs in the player's Steam folder, asks the player only when it cannot, and choosing MULTIPLAYER on the title with no folder found asks for the folder) |
| **Prerequisites** | T1064 (code mods and their `needs`), T1370 (a mod's title row, host API 1.5), T435 (the launcher's folder picker and Steam library search) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; rewrite branch `claude/project-thread-po6xpe` in a worktree of its own (`..\KH2-Re-Written-steamfind`, beside the main checkout), made from local `main` `abc83dd3` (T1370). The main checkout holds other threads' uncommitted work in the same files, so this change is kept apart until it is merged. `abc83dd3` itself does not build (lines of T1352 and other commits slipped out of place in `visual/src/room.rs`, `main/src/cutscene.rs`, `cutscene/load.rs`, `test_room/room_load.rs`; the main checkout's uncommitted copies have them right). The branch carries the `room.rs` fix; the builds, lints and runs below were made with this change applied to `a1ba09ca` (T1370's own commit, which builds). |

Private evidence (outside the checkout): title runs under `%SystemDrive%\kh2-codemods-scratch\mpmod\runs` (`find1` to `find4`), the test mods folder `%SystemDrive%\kh2-codemods-scratch\mpmod\mods-find` (`mods.json` with nothing chosen at each start).

## What changed

1. **`"find"` on a need** (`code_mods::spec::Find`): `steam_app`, `path` (plain names inside the app's folder) and `has` (files that must be there). A block the game cannot use is warned about and the need is asked for as before. A game older than this ignores the block (unknown keys in a need were never read), so no host API version change.
2. **Steam's folders** (`launcher::install`): `steam_libraries` now starts from Steam's own registry entries (`HKCU\Software\Valve\Steam` `SteamPath`, then `HKLM` `InstallPath`, 32-bit view then 64-bit; `crash_report::steam_folders`, the crate that already reads the registry) before the default folders, and keeps each library once however it was written. `steam_app_folders(app)` reads each library's `appmanifest_<app>.acf` `installdir`; `detect_installs` uses it.
3. **Found by itself** (`mods::find_needs`, `find_need`, `fit_need`): each enabled code mod's need with nothing usable chosen (never chosen, skipped, or gone since) is looked for: for the collection's app 2552430 the game folder the launcher bound first, then the app in every Steam library; found, it is chosen and saved in `mods.json`. A chosen file that is gone and not found again is forgotten, so the game asks. It runs as the launcher starts the game (before its Locate/Skip question), on a start without the launcher (not unattended), on Shift+R, and when a title row is chosen.
4. **The question takes the game's folder too** (`fit_need`): the launcher's Locate and the title's picker accept the folder itself or the app's folder above it (`<choice>/<path>` is taken when it fits).
5. **The title row asks** (`mods::code::choose_title_row`): choosing a mod's title row looks for its needs and hands the found ones to the running mod (`code_mods::Runtime::set_need`, read from its next call). One still missing opens File Explorer's folder picker (on Steam's games folder) before the mod's menu; the title takes no input while it is open. A choice that is not it asks once more ("That is not it"), then gives the title back; closing the picker gives the title back; a good choice is saved, handed to the mod, and the mod's menu opens. Unattended runs never open the picker.
6. **The KH2 Multiplayer mod** (its own repository, `1378dc5`, `ada8291`): `mod.json` `"find": { "steam_app": 2552430, "path": "Image/dt", "has": ["kh2_first.hed", "kh2_first.pkg"] }`; when the row is chosen without its art the mod asks for a long next tick (`tick_budget`, reading the camp menu, font and sounds takes longer than a 16 ms tick, which turned it off in run `find2`) and reads the art then.
7. **Docs**: `code-mods-design.md`, `api-reference.md` (Needs), `mod.schema.json`.

## Checks

| Check | Result |
| --- | --- |
| `cargo build --release --locked -p main --bin KH2RW` (on `a1ba09ca` + this change) | PASS |
| `cargo test --locked -p code_mods need_find_hint_and_a_need_chosen_while_running` (new: the hint read, a bad one warned about and left out; a mod's `need_size` fails before `set_need` and reads the synthetic file after) | PASS |
| `cargo test --locked -p main --lib a_need_fits_its_folder_or_the_game_folder_above` (new: synthetic folders) | NOT RUN: `main`'s test build already fails at the base (`enemy::damage::Hit` `tr_reaction`, not this change) |
| `cargo clippy --locked -p code_mods -p crash_report --all-targets -- -D warnings` with `chunks_exact_to_as_chunks` and `manual_checked_ops` allowed (two findings already in `data/src/worlds.rs` stop the plain run first) | PASS |
| `cargo clippy --locked --no-deps -p main --lib --bins -- -D warnings` | stops only on the three findings already in the base (`boss.rs:59`, `reaction_command.rs:553`, `room_simulate.rs:850`, as T1370 found), none in this change |
| `rustfmt --edition 2024 --check` on the changed files | PASS (`creator.rs`, not changed here, is reported as it already was at `abc83dd3`) |
| Title run `find4`, sandbox title, `mods.json` with nothing chosen, scripted presses to MULTIPLAYER (unattended: no picker): the mod starts without its art; choosing the row logs the folder found in the Steam install, `mods.json` keeps `...\KINGDOM HEARTS -HD 1.5+2.5 ReMIX-\Image\dt`, the running mod reads it, and the camp-look menu is drawn 80 ticks later | PASS |
| Title run `find3`, the folder already chosen (the case after the game found it as it started) | PASS (menu drawn) |
| The launcher's start finding it before the question, File Explorer's picker by hand (cancel, a wrong folder, the game's folder, `Image\dt`), a Steam library on another drive | NOT RUN (needs a person at the PC; this PC has one Steam library) |

## Uncertainty

- Only this PC's Steam setup was seen (one library, `SteamPath` written in lower case with `/`).
- The picker has no owner window; after it closes Windows gives focus back to the last active window, which is the game's in the cases tried by the launcher, not checked from the title.
- Only the first missing need of a title row's mod is asked for at a time; a mod with several asks for each in turn.

## Verdict

PASS at build, targeted test and title-run level for the folder found by itself; the picker and the launcher start NOT RUN.

## Next task

Merge into local `main` with the main checkout's uncommitted code-mod work (host API 1.4) when the owner says so.

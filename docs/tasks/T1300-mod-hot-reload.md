# T1300 — Shift+R reloads the mods; confirm skips the title's opening

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1300 |
| **Gate** | none (rewrite design: the original has no mods, and its title skips only the intro); no gate advanced |
| **Owner** | Claude (owner's request in the project thread, 2026-12-14) |
| **Prerequisites** | T729 (mods folder and Mods screen), T1064 (code mods), T1071 (mod formats) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite on local `main` |

No private evidence: the change is rewrite design. The tests use synthetic digests and press bits.

## Asked

"i want an easy way to reload installed mods instantly by just doing shift + r and that hot reloads the game and instantly applies new mods or changes. depending on what mods were added it should say oh u need to restart the game to reload these mods. also make the main menu skipping able by just pressing the confirm button like space or enter or A or X."

## Found

- The enabled mods are applied once as the process starts (`mods::apply_at_start`). `active_files` builds the file table (`data::mod_files::set`) and also does start-only work: the Creator Kit's creations (`CREATED`, a `OnceLock`), new enemies, item models, made enemies' objects and made rooms' story flags. The file table itself can be swapped while the game runs: reads go through a lock and a generation count, and the first index lists added files again for a new generation (`ProbeSource::open_index`).
- Code mods start once (`code::start`, guarded by `STARTED`); `code_mods::Runtime::stop` runs `kh2_stop` once for the process.
- The title's main layout plays the boot splash (scene 8), the start fade (17) and the intro (12/13). Only the intro skipped, on Decide or Start (FUN_1402b35a0). The PC's default keys: Enter is Cross (Decide) and Space is Circle (Back); the pad's Cross / A is Decide, or Circle with the Japanese confirm (`Bindings::swap_confirm`).

## Changes

- `mods::hot_reload` (new): Shift+R in any part (the title, the world map, the field; app-level systems in `host.rs`). Not while the debug menu's search line takes letters, Game Settings is up (key binding), a code mod waits for a key, or the next part loads (a notice asks to wait).
  - Each mod is reduced to digests (`Look`): its file-table part (files, edits, kept-to-installed paths, optional parts on, every file's size and time or its archive CRC), what is built at start (creations, spells, items, enemies, models, made edits, `create/cutscenes`), its code (spec, `mod.wasm`) and whether its code needs a file not asked for yet.
  - `plan` compares the start, the applied state and the new read. File-table changes, mods turned on or off, added and removed mods, and the mods' order apply live. Code changes restart the code mods. Start-only Creator Kit content and code mods with open `needs` are named for a restart. An unreadable mod is kept as applied.
  - Live: the file table is built again without the start-only work (`mods::replacement_files`, split out of `active_files`), keeping the start's creations and made-room edits; code mods end (`Runtime::end`, split out of `stop`) and start again (`code::restart`); in the field the room is warped to its own entrance 0 (`field_room`) so it reads the new files.
  - A notice at the bottom of the screen in the launcher's system font ("Mods reloaded: 3 changes applied", or "Mods reloaded. N changes applied." with "Restart the game to load: <mods>" and why), drawn before the 2D layer's present (`visual::overlay::Ui2dPresent`, new set). The log lists every mod.
- `visual::title::skips_to_rows`: on the boot splash, the start fade and the intro, any of Decide, Start and Back skips to the rows (the music starts when the intro was not reached). The next confirm picks a row as before.
- Docs: `docs/controls.md`, `docs/mods.md` ("Reloading mods (Shift+R)" and the developer notes), `docs/modding/tutorial.md`, `docs/modding/testing.md`, and the same text in `docs/modding/FOR-AI.md`.

## Checks

Evidence (outside the checkout): the task's run folder `mod-hot-reload-20261214` (screenshots and run logs).

| Check | Result |
| --- | --- |
| `cargo check -p main --locked` | PASS |
| `cargo test -p main --locked --lib hot_reload` (`reload_plan_applies_live_and_names_restarts`) | PASS |
| `cargo test -p visual --locked --lib title::tests` (`confirm_skips_the_opening`) | PASS |
| `cargo clippy -p main -p visual -p code_mods --lib --tests --locked` | PASS for the touched files; `-D warnings` stops first in `data` on other uncommitted work (`worlds.rs`), not this change |
| `rustfmt --check` on the touched files (this change's lines) | PASS |
| Release build (`tools\Build-Launcher.ps1`, `target\release\KH2RW Launcher.exe`) | PASS |
| Title, unattended (`--autoplay-settings`, `KH2RW_TITLE_PRESSES=160:decide` / `160:cancel`, captures at 150 and 230) | PASS: the rows are up at 230 after Decide and after Back (Space); with no press the intro still plays at 230 (`title-skip`, `title-skip-space`, `title-no-press`) |
| Title, a normal window: Enter 6 s after start (on the boot splash) | PASS: the rows are up 0.8 s later (`title-1-after-enter.png`) |
| Shift+R on the title, a normal window, `KH2RW_MODS_DIR` a new empty folder, keys sent as scan codes | PASS: nothing changed says "Mods reloaded: nothing changed"; a folder mod with one file dropped in says "1 change applied" and the table holds 1 file; a mod with a `create/attacks` recipe dropped in says "Restart the game to load: Moves Test (its new moves ... are built as the game starts)" (`shift-r-*.png`, `shift-r.err.txt`) |
| Shift+R in the field (room entered again) and on the world map | NOT RUN |
| A code mod restarted by Shift+R | NOT RUN (covered by the plan test only) |
| Full test suite | NOT RUN (project rule: one or two focused tests) |

## Uncertainty

- [R] What a part read once and keeps (Sora's and the party's models, the HUD, menus, sound banks already open) shows a replaced file only after the next part change or a restart; the room warp re-reads the room's own files.
- [R] The room warp puts Sora at the room's entrance 0, as the debug menu's Warp does.
- [R] Left Shift and R are also L1 and R1 in the PC's default keys, so in the field the chord also reaches Sora for that frame (the warp follows when files changed).
- [U] A restarted code mod's old HUD textures in the field are replaced when it uploads them again; a mod that never uploads a texture again under the same id keeps the old one on screen until the part changes. Not seen; not tested.
- [I] Creator Kit table recipes (maps, text, missions) are read into edits when the folder is scanned, so they reload live; creations and spells need a restart (Mythril Studio's own move reload is separate and unchanged).

## Verdict

PASS at unit, build and title-run level. The field's room reload and a code mod's restart are NOT RUN in the game.

## Next

Reload sound banks and models already loaded by the field on Shift+R, if the owner wants changed models live without leaving the room.

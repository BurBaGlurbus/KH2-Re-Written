# T729 — Mods: a mods folder, a MODS row on the title and a screen to turn each mod on or off

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-18. burba asked in the project thread for "a comprehensive and easy, user friendly, modding
system": download a folder, drag it into a mods folder, and a mods option on the main menu to enable and disable
mods, with a logo, a description and a name. The coordinator briefed the details. Gate: none advanced; no game rule
changes. Prerequisites: T381 (the sandbox title's one row), T521 (the Game Settings overlay's look). Build identity:
local `main` at `8a61a835`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read
only, through the usual bound and verified session.

All of this is rewrite design: the original has no mods. Nothing here is a claim about the original's behaviour.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`run-title.sh`, the test mods folders `mods`,
`mods-many`, `mods-empty`, `mods-orig`, `mods-bad`, the capture sets `base`, `ui1`-`ui3`, `many`, `empty`,
`orig`, `bad`, `final`, `idle`, their `.err` output and logs).

## What a mod is

A folder in the `mods` folder with a `mod.json` (name, author, version, description, logo, `enabled_by_default`), a
PNG logo and a `files` folder. Each file under `files` replaces the installed file of the same path
(`files/obj/P_EX100.mdlx`); a file under `files/remastered/<path>/<picture name>` replaces one of the remastered
pictures stored after that file. The player guide and the modder guide are `docs/mods.md`; the template is
`docs/mod-template/`.

The folder is `mods` beside the executable, the checkout's `mods` for a build run from its checkout, and
`Internal storage/KH2RW/mods` on Android. Which mods are on is kept in `mods.json` beside `launcher.json`, by
folder name.

## Changes

- `source/data/src/mod_files.rs` (new): the process-wide table of the enabled mods' files, keyed by the MD5 of the
  installed file's path (the package index's own key), and for a remastered picture by that key and the picture's
  name. `original_payload::read_original_limited` returns a mod's bytes for an entry the table names (the entry's
  own header is still read, its lengths set to the replacement's); `replacement_payload::read_replacements` swaps a
  named picture's bytes and declared length. With no table set, both behave as before. A replacement that cannot be
  read, or is over the caller's size limit, is skipped with one warning line and the installed bytes are used.
- `source/main/src/mods.rs` (new): `mods_dir`, `scan` (mods in folder-name order, then what could not be read: a
  folder with no `mod.json`, a `mod.json` that does not parse, an archive still packed), a lenient `mod.json` read
  (UTF-8 mark dropped, numbers accepted as text, wrong types and a logo outside the folder become warnings, text
  cut to length), a `mod.json` one folder down accepted (an archive unpacked into a folder of its own), the bounded
  walk of `files`, `State` / `load_state` / `save_state`, `active_files` (the higher mod in the list keeps a
  contested file; the loser is told), `check_against` (files that match nothing installed), `apply_at_start`.
- `source/main/src/host.rs`: `apply_at_start` before the first part loads. Unattended runs load no mods unless
  `KH2RW_MODS_DIR` names a folder, so captures, tours and comparisons stay on the installed files.
- `source/main/src/mods/screen.rs` (new): the Mods screen, drawn with the collection's `setting_1525.l2d` as the
  Game Settings overlay is (background node 101, list frame layout 150, rows layout 700, light cursor, question
  window 650, menu font, se7777 sounds). The overlay's title band has GAME SETTINGS drawn into it, so the band and
  rules here are plain shapes in its place and colour. Ten rows show at once and the list scrolls. The folder is
  read when the screen opens and again when its listing changes while the screen is up. Decide toggles and saves;
  leaving after a change asks to restart and starts the program again with the same arguments.
- `source/visual/src/title.rs`: the sandbox title has two rows. MODS is set from the title art's own letters in
  LOAD's place (M of NEW GAME, O and D of LOAD, S of SQUARE ENIX), so the layout's second cursor scene lights it;
  `Event::OpenMods`. The story title (the developer list's) is unchanged.
- `source/main/src/title.rs`: the screen's resource and systems; the title's frame waits while it is up, as under
  the Game Settings overlay; Esc there backs out and does not quit; `KH2RW_TITLE_PRESSES` scripts the rows in an
  `--autoplay-settings` run.
- `source/main/src/game_settings.rs`: `look`, `ask_window`, `Press`, `presses`, `parse_script` and `press_named`
  opened to the crate for the screen.
- `source/main/src/launcher.rs`: "The game could not go on" names the mods that are on and where to take them out.
- `docs/mods.md`, `docs/mod-template/`, `mods/README.md`, `README.md`, `docs/folder-guide.md`, `.gitignore`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib mods_folder` (synthetic bytes: a good mod, a broken `mod.json`, a folder without one, an archive, a contested file, the saved state, files that match nothing) | PASS (1 test) |
| Title capture, sandbox: CONTINUE and MODS, the cursor on MODS (`ui1/title-01`) | PASS |
| Mods screen with six test entries (`ui1`, `ui3`): names, On / Off, logo, author, version, description wrapped, "No logo", a logo that is not a PNG, a file that matches nothing, the three left-out entries with their reasons, Open mods folder with the path | PASS |
| Decide turns a mod on, `mods.json` written, the help line says the change waits for a start (`ui2` log `mod_set`, `ui3/title-00`) | PASS |
| A remastered picture replaced: a mod's tinted `US_title_2ld8.png` is what the title draws (`ui2/title-00` against `base/title-00`) | PASS |
| The restart question on leaving after a change (`ui2/title-05`); Yes starts the program again and the first copy leaves (`ui3` log `mods_close` restarted, checked once with a temporary switch since an unattended run does not restart) | PASS |
| Thirteen mods: ten rows, the list scrolls with the cursor, the template folder reads as a mod (`many`) | PASS |
| An empty mods folder (`empty`) | PASS |
| A replaced original file: a mod's byte-for-byte copy of `menu/us/title.2ld` loads the title as before, and 5,000 random bytes in its place are refused by the title's reader ("invalid BAR signature/header"), so the mod's bytes are the ones read (`orig`, `bad`) | PASS |
| `tools/Build-Android.ps1 -Clippy` (Android target) | PASS |
| A replaced model, sound or table seen or heard in play | NOT RUN |
| A person at the keyboard or pad on the screen; Open mods folder opening File Explorer; the restart from a double-clicked launcher | NOT RUN |
| Android on a phone (the folder, the screen by touch) and Linux | NOT RUN |
| The "could not go on" line with a mod that breaks a part | NOT RUN |

## Uncertainty

- Replacement was shown on the title's files only (one picture, one layout file). No capture shows a replaced
  model, sound or table in a field.
- The picture names and file paths a modder needs are the installed packages' own. That folders made by other
  tools use the same names was not checked, so the guide does not say so.
- A mod's file is not checked beyond its size before a part decodes it. A file the decoders refuse stops that part
  with the launcher's problem screen; it is not skipped.
- Parts keep what they decoded (the title prefetches the world map, the preloader builds ahead), so a change is
  applied only at a start. Applying in place was not tried.
- The screen takes keys and the pad; the mouse and row taps are not handled on it (the touch menu buttons should
  reach it as pad presses, not checked).

## Open, for the owner

- A missing or unreadable logo shows "No logo" and a warning, and the mod still works; the brief said to skip such
  a mod.
- New mods start On unless their `mod.json` says otherwise.
- The order that settles a contested file is the folder names'; there is no reordering on the screen.
- The story title (New Game, Load, Back) has no MODS row.
- Mods can only replace files that exist; adding files, and reading other tools' mod formats, are not built.

Next: the owner's try of the screen; then whichever of the open points they choose.

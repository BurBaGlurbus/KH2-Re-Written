# T1343: Load Game's "Import save": a file picker and a list of the file's saves

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner request 2026-12-16 (in Load Game, an Import save option next to Delete save; it opens a folder to find the save file, and opening it shows the saves in it). Follows T1342. |
| **Owner** | Steam save import thread, 2026-12-16. |
| **Prerequisites** | T1342 (`save::slot_files`, `save_import`, `KH2RW_NN` files), T1189 (file menu art), T724 (touch). |
| **Build/source identity** | local main after 195ca427; the owner's KHIIFM.png (private, not in Git). |

## What changed [rewrite design: the original has no import]

- Load Game (the title's Load list) shows "Import save" after "Delete file" on the help's button line, with the
  Square prompt (X on an Xbox pad, the Square key cap on a keyboard: right click or Right Shift by default).
  Square, a left click on the prompt, or a tap on it (touch) chooses it. Shown where the picker exists (Windows).
- Choosing it opens Windows' own file dialog (`rfd`, already a dependency) on its own thread, so the game keeps
  drawing. It opens in the Steam account's save folder of the original (`My Games\KINGDOM HEARTS HD 1.5+2.5
  ReMIX\Steam\<id>`) when there is one account, else the Steam folder, else Documents. Filters: KH2 save files
  (*.png) and All files. While it is open the menu takes no presses (a pad still reaches the game window); after
  it closes, presses wait until every button is let go.
- The chosen file is read the same way as a dropped one (`save_import::read_saves`, shared with drag and drop): a
  Steam container gives every slot, a `KH2RW_NN` file its one slot. A file that is no save leaves the Load list
  up and shows a notice with the reason ("title-00.png is not a KH2 save file (the PNG has no sqEX save chunk)").
- The import list (`save::menu::Kind::Import`, `Purpose::Import`) is the Load list's own screen: tab "Import",
  the same cards (slot, place, level, munny, mode, play time), opening on the file's first save. Decide picks or
  unpicks the save under the cursor (picked cards turn white); the help shows how many are picked and the cursor
  save's date from its directory entry, on the PC's clock; Square asks to import the picked ones (the cursor's
  when none is picked), Triangle picks all and asks. The question: "Import the picked saves? A save already in a
  slot is kept as a backup." Yes writes them (`save_import::import_slots`, the T1342 `.bak` rule), shows the
  notice of what was written, and the Load list comes back read again with the cursor on the first imported slot.
  Back (or No, then Back) returns to the Load list with nothing written.
- `crash_report::utc_offset_seconds` (the PC clock's offset from UTC, by `GetLocalTime`) dates the saves.
- Test aid `KH2RW_TEST_IMPORT=<file>`: the picker answers that file at once. `--autoplay-settings` presses take
  `left`, `right`, `square` and `triangle` too.

## Evidence (private, outside the checkout)

`%USERPROFILE%\kh2-issues-out\steam-save-import\import-button\`: `game-run.ps1` (unattended start on a copy of
the owner's saves folder), `runs\`, `saves-run*\` (copies; the owner's folder was only read).

- `run2`: Load list with "Import save" (`title-00`), the import list (`title-01`), 01 and 04 picked (`title-03`),
  the question (`title-04`, `-05`), the Load list after the import with the notice "Imported KHIIFM.png: slots
  01, 04", "Slot 01 held another save: kept as KH2RW_01.bak" and the cursor on 01 (`title-06`); slot 01 loaded:
  Disney Castle, the Hall of the Cornerstone, LV 99 (`room\test-room-01`). Folder after: `KH2RW_01`, `.bak`,
  `KH2RW_04`, 94-96.
- `run3-not-a-save`: a screenshot PNG picked: the notice, no file written.
- `run4-help-line`: the shortened help line ("Picked 1/7. Saved 2021-04-08 05:38"), Triangle picks all seven and
  asks, Back twice returns to the Load list; no file written.

## Checks

- `cargo test -p save --lib slot_files`: PASS (the container reader the import list uses).
- Release launcher rebuilt (`tools/Build-Launcher.ps1`, as build.bat): PASS. rustfmt on the changed files: PASS.
- `cargo clippy -p save -p visual -p crash_report -p main --all-targets --no-deps -D warnings`: no finding in the
  changed files; FAIL on the four findings already open in files other threads hold (boss.rs,
  reaction_command.rs, room_simulate.rs, world_map/made.rs).
- The real Windows dialog opened by a person, and a real click / tap on the prompt: NOT RUN. Real key presses
  sent to the game were refused the foreground by Windows while the owner used the PC, so I stopped; the picker
  was answered by the test aid in the runs above.
- Full test suite: NOT RUN (project rule).

## Uncertainty

- [I] The prompt's click box is measured from the help's drawn glyphs (the line's right end, as wide as the
  label); checked only by reading the code, not by a click.
- The owner asked for the option "on the top right"; it sits right of "Delete file", on the help's line at the
  bottom right, where Delete is drawn.

## Verdict

PASS at unit, build and unattended game-run level (import of two slots with a backup, load of one, a non-save
file, Import all, cancel). The dialog and mouse/touch by a person: NOT RUN.

## Next

The owner tries Import save with the real dialog and a mouse click; say if the option should move to the top of
the screen.

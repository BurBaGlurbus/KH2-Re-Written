# T764 — Mythril Studio: projects are `.msp` files

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-22. Ask (owner, in the project thread): "and rmember project files are saved as .mw files and
mod exports are .kh2mod", corrected minutes later: "sorry project fiels should be .ws", then "im so sorry it should be .msp". Gate: none advanced; rewrite design. Prerequisites: T763. Build identity: branch
`wip/creation-flow` from `de692db6`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: the session's scratch folder (`menutest.py` cases `msp` and the new-project run; pictures
`mw0`, `mw2`, `mw4`; scratch projects folder `qs6`).

## Before

Exports were `.kh2mod` already. A project was a folder with a `mod.json`; Open Project chose a folder.

## Changes

1. `creator_app/project_file.rs` (new): a `.msp` is a ZIP of the project. `unpack` (a copy under the state folder's
   `.projects`, unpacked again when the file changed elsewhere; entries with `..`, `.` or a drive left out),
   `save_if_changed` (the copy written back when its newest change is past the last match), `adopt` (a new project's
   first file), `convert` (a folder project's `.msp` beside it, the folder left as it is), `free_file` (named as the
   project, less the characters Windows refuses).
2. Listing and recent (`workshop::projects`, `recent`, `Project::file`, `Project::key`): `.msp` files, folder projects
   converted once; the recent list keeps `.msp` paths.
3. New, Open (a file picker for `.msp`), Duplicate, Delete and the undo of a new project work on the file
   (`actions::new_project`, `open_project`, `workshop::duplicate`, `delete`).
4. Writing: `actions::save_project_files` from `tick` (0.3 s after a saved change, every 3 s otherwise), on window close
   and on File > Exit. File > Show Project File opens the folder holding the `.msp`; Home's Open project says ".msp
   project file".

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `a_project_file_round_trips` (synthetic: a folder converted to `.msp`, unpacked, a change written back and read by a fresh unpack, the old folder unchanged) | PASS |
| Real input: the fixture's folder project listed as `key-test.msp`; a hit deleted in the builder and File > Exit: the `.msp` holds one hit, the old folder still two | PASS |
| Real input: Create blank project named "Downward Verdict" makes `Downward Verdict.msp` holding `mod.json`; Ctrl+N in the Studio asks a new project's name (`mw4`) | PASS |
| Open Project's file picker, Duplicate, Delete, a `.msp` copied in from elsewhere | NOT RUN (the picker is the system's own window) |
| Full test suite (by instruction) | NOT RUN |

## Uncertainty

- Ctrl+N on Home does nothing yet (Home's keys are its own); the Create blank project card does the same.
- A `.msp` changed elsewhere while the Studio has unwritten changes in its copy is unpacked again over them.

## Follow-up: the Studio's logo

The owner gave Mythril Studio's logo in the thread ("this is the logo for mythril studio"). It is cropped to its
drawing (720x389, transparent) in `source/main/assets/mythril-studio-logo.png`, built into the program
(`art::STUDIO_LOGO`), and shown on Home (108 px high, in place of the game's logo and the "MYTHRIL STUDIO" letters)
and at the top of the sidebar. The game's KH2 logo is no longer read. Checked by pictures `lg0` (Home) and `lg1`
(sidebar): PASS.

Then the app logo ("and the application logo"): cropped square with a little room (`assets/mythril-studio-icon.png`,
256 px) and an `.ico` of 16 to 256 px. `source/main/build.rs` (new) turns the `.ico` into a `.res` (each image an
`RT_ICON`, one `RT_GROUP_ICON`) linked into `KH2RWCreatorKit` only (`rustc-link-arg-bin`, MSVC targets);
`creator_app::window_icon` sets it on the window, title bar and taskbar (winit `set_window_icon`,
`set_taskbar_icon`; `winit` =0.30.13 added to `main`, the version Bevy already uses). Checks: the debug program's
icon as Windows reads it (`ExtractAssociatedIcon`, picture `exeicon`) is the app logo, PASS; the running window
answers `WM_GETICON` with an icon for both small and big (`winicon.py`), PASS; clippy PASS. The release
`Mythril Studio.exe` not rebuilt (the Studio was open).

Verdict: PASS for the rows above; NOT RUN rows stay open.

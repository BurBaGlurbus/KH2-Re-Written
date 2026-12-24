# T730 — Mods as `.kh2mod` files read in place; the first launch makes its folders and files

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-18. burba wrote in the project thread, while T729 was being built: "instead of a folder i
want it to be a new fileformat called .kh2mod which is basicalkly would be an exported zip whihc u just drag in and
it just reads", and "make it so some folders generate when the launcher is first opened, like settings json, and
mods folder and anythign else thats relevant". Gate: none advanced; no game rule changes. Prerequisites: T729.
Build identity: local `main` at `c89fb2cf`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's
Steam KH2FM, read only, through the usual bound and verified session.

All of this is rewrite design: the original has no mods.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`mods-packed` with a `.kh2mod` made by PowerShell's
`Compress-Archive`, the capture sets `packed` and `packed2`, their logs; `first`, an empty folder the launcher was
opened in once).

## Changes

- `source/data/src/zip_archive.rs` (new): a ZIP reader and writer on the `flate2` and `crc32fast` the package
  already uses (no new dependency). `list` reads the central directory (ZIP64 end record and extra fields
  included), `read` one entry (Store or Deflate) within the caller's size limit with its CRC-32 checked; encrypted
  entries and other methods are refused by name. `Writer` makes Deflate or Store entries with UTF-8 names, below
  4 GiB.
- `source/data/src/mod_files.rs`: a mod's file is a `Source`: a file on disk, or one entry of an archive, read out
  of it when the game asks for the file it replaces. Nothing is unpacked to disk.
- `source/main/src/mods.rs`: a `.kh2mod` (or a `.zip`) in the mods folder is a mod, with `mod.json` at its top or
  inside its one top folder; entry paths that leave the mod are dropped. A folder with a `mod.json` is still a mod
  (how one is made and tried). `.7z` and `.rar` are listed as unreadable. `export` packs a folder mod into
  `mods/exported/<folder name>.kh2mod` (written beside and renamed over); `exported` is not read as a mod.
  `make_first_files`: the mods folder, a `README.txt` in it, `mods.json`.
- `source/main/src/mods/screen.rs`: Insert (the pad's Start) on a folder mod exports it on a thread, says where the
  file went and opens that folder; a packed mod's logo is read out of its archive; the words name `.kh2mod` files.
- `source/main/src/launcher/install.rs`, `launcher.rs`: `make_first_files` on the launcher's first open in a run:
  `launcher.json` at its defaults, `saves`, and the mods' files, each only where missing.
  `kh2fm-settings.json` is not made ahead: a missing file is how the title knows to ask the keyboard layout
  (`SettingsRes::first_run`), and it is written when that is answered.
- `docs/mods.md` rewritten around `.kh2mod`, with what the first launch makes; `docs/mod-template/README.md`,
  `mods/README.md`, `README.md`, `docs/folder-guide.md`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `tools/Build-Android.ps1 -Clippy` (Android target) | PASS |
| `cargo test -p main --locked --lib mods_folder` (synthetic bytes: a folder mod, a `.kh2mod` written by `Writer` with its files one folder in, a file read out of it and its size limit, an entry path that leaves the mod, a file that is not a ZIP, a `.rar`, the `exported` folder skipped, an export read back, the first files made once) | PASS (1 test) |
| A `.kh2mod` made by `Compress-Archive` from the T729 test folder: listed with its logo, name, author, version and description, and its tinted `US_title_2ld8.png` is what the title draws (`packed/title-00`, `title-01`) | PASS |
| A file that is not an archive, named `.kh2mod`: listed with the reason, left out (`packed/title-01`) | PASS |
| Insert on a folder mod: `exported/my-template.kh2mod` written, the note shown (`packed2/title-01`, log `mod_exported`) | PASS |
| That export opened by .NET's `ZipFile` (every entry read in full) and by `Expand-Archive` | PASS |
| The launcher opened once in an empty folder: `launcher.json`, `saves`, `mods`, `mods/README.txt`, `mods.json` made, and nothing else (`first`) | PASS |
| A `.kh2mod` made with Explorer's "Compress to ZIP file", 7-Zip or a phone | NOT RUN |
| A ZIP64 archive (over 4 GiB or 65,535 files) | NOT RUN: the code path is untested |
| A person at the keyboard or pad; the exported folder opening in File Explorer; Android and Linux | NOT RUN |

## Uncertainty

- The reader was run on archives from two writers only (its own and .NET's). Deflate64, which Explorer uses for
  very large files, is refused with a message rather than read.
- An archive's file is opened and its entry inflated on each read of a replaced file; the cost in play was not
  measured.
- The export runs on a thread and the screen stays live, but a second export waits for the first.

Next: the owner's try of a `.kh2mod` by double-click.

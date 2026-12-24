# T731 — OpenKH mods dropped into the mods folder: `copy` and `binarc`

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-18. burba asked in the project thread: "can you add support for openkh mod support by just
dragging in the mod same way as a kh2mod. here is the openkh repo https://github.com/OpenKH/OpenKh". Gate: none
advanced; no game rule changes. Prerequisites: T729, T730. Build identity: local `main` at `41f058e6`, package
0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read only, through the usual bound and
verified session.

Rewrite design; the mod format is OpenKH's. Primary source: OpenKH at commit
`41ac7b5fc542e92aa56b6b9b89973360877a5d96` (2026-11-15), read in a private clone: `OpenKh.Patcher/Metadata.cs`,
`OpenKh.Patcher/PatcherProcessor.cs` (`Patch`, `PatchFile`, `CopyFile`, `PatchBinarc`), `OpenKh.Kh2/Bar.cs`
(`EntryType`), `OpenKh.Tools.ModsManager/Services/ModsService.cs` (`mod.yml`, `icon.png`, `preview.png`), and the
examples in `docs/tool/GUI.ModsManager/creatingMods.md`. No OpenKH code or mod is in this repository; NOTICE names
what was followed.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`openkh-src` the clone, `openkh-test-src` and
`mods-openkh` a test mod written for this task and zipped one folder in, `mods-openkh-bad`, the capture sets
`openkh`, `openkh2`, `openkh-bad` and their output).

## What is applied, and what is not

| `mod.yml` | Here |
| --- | --- |
| `title`, `originalAuthor`, `description`, `icon.png` (else `preview.png`) | Shown on the Mods screen |
| `method: copy`, also to a name under `remastered/` | Applied (T729's file and picture replacement) |
| `method: binarc` / `bar`, parts `copy` or `binarc`, by name and type or by `index` | Applied as the file is read |
| `multi` | Applied |
| `platform: ps2`, another `game`, a mod or collection for another game | Skipped / left out, as the patcher does on PC |
| `listpatch`, `kh2msg`, `areadatascript`, `spawnpoint`, `bdscript`, `imgd`, `imgz`, `fac`, `synthpatch`, `bbsarc`, `kh1ardresource` | Not built: counted and named on the screen |
| `type: internal`, `raw/` names | Not built |
| `scripts/`, `dlls/` | Never run, by the T729 rule that nothing of a mod is run |
| `collectionOptional` | Left off (the patcher leaves them off until chosen) |
| `dependencies` | Named only |

Differences from the patcher that are this project's own: an unknown method is left out (the patcher falls back to
`copy` with a warning); when several enabled mods edit the same BAR file the edits are made lowest mod first, on
top of the highest mod's whole-file replacement if there is one.

## Changes

- `source/data/src/yaml_subset.rs` (new): a reader for the YAML `mod.yml` files are written in (block maps and
  lists, lists at their key's indentation, plain, quoted, `|` and `>` text, one-line flow lists and maps,
  comments); anchors, tags, tabs for indentation and several documents are refused with the line. No new
  dependency.
- `source/data/src/mod_files.rs`: `BarEdit` / `BarContent`, `bar_entry_type` (OpenKH's names), `apply_edits` on
  `data::bar`'s reader and writer (a fresh layout after an edit), `ModFiles::add_edits`, `edited`.
  `original_payload::read_original_limited` applies the edits to the installed bytes or to a mod's replacement.
- `source/main/src/mods/openkh.rs` (new): `mod.yml` to a `Mod` with its files, its edits and its warnings.
- `source/main/src/mods.rs`: a folder or archive with a `mod.yml` is a mod (a `mod.json` wins when both are
  there); `Mod::openkh`, `Mod::edits`; edits in `active_files` and `check_against`.
- `source/main/src/mods/screen.rs`: "Changes N files", "OpenKH mod".
- `docs/mods.md` (OpenKH mods), `NOTICE`.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `tools/Build-Android.ps1 -Clippy` (Android target) | PASS |
| `cargo test -p main --locked --lib mods_folder` (now also: a `mod.yml` in the Mods Manager's style with a comment, a quoted name, folded text, `multi`, a flow list, a `copy`, a `binarc` with a `copy` part and a `listpatch` part, a script; its edit made on a synthetic BAR) | PASS (1 test) |
| The test mod as a ZIP one folder in (as a repository download is laid out): listed with title, author, description and icon, "Changes 2 files", the left-out parts counted and named, the missing files and the dependency named (`openkh2/title-01`) | PASS |
| Its `remastered/...` `copy` drawn on the title (`openkh2/title-00`) | PASS |
| Its `binarc` edit made: the title loads with the `titl` layout entry put back from the mod, and is refused ("not a LAYD") when that entry is 3,000 random bytes (`openkh`, `openkh-bad`) | PASS |
| A `mod.yml` for another game, and one indented with a tab: listed with the reason, left out | PASS |
| A published OpenKH mod | NOT RUN: none was downloaded |
| A `binarc` edit of a model, motion set or sound archive seen or heard in play | NOT RUN |
| A person at the controls; Android and Linux | NOT RUN |

## Uncertainty

- The YAML reader is a subset checked against the styles in OpenKH's guide and one test file. A published
  `mod.yml` may use something it refuses; the mod is then listed with the line, not loaded wrongly.
- A BAR written after an edit has payloads in table order at 16-byte boundaries. OpenKH's writer has rules for
  motion sets (`motionsetType`) that are not followed, so an edited `.mset` may not read as the game expects.
- Region folders: an asset named for `jp` or `fm` paths matches nothing in an install that has `us`, and the Mods
  screen says so; no name is remapped.
- How much of the published KH2 mods this covers is not measured. The methods left out are the ones gameplay and
  randomizer mods use.

Next: the owner's try with an OpenKH mod they use; then the converters (`imgd`, `kh2msg`, `listpatch`) by need.

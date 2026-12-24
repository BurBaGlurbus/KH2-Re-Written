# T745 — `.kh2pcpatch` patches (KHPCPatchManager) in the mods folder

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. (Committed as 55c63bea under the number T744, which the Creator Kit branch also took; renumbered.) burba, project thread 22:16Z: "i tired putting in a openkh mod and it didnt find it so i
want you to give this file and i want you to make support for it", with `HD Original Title Screen Steam
Release.kh2pcpatch` (a Nexus Mods download, a KHPCPatchManager patch, not an OpenKH mod). Branch
`wt/openkh-mods`. Gate: none advanced; no game rule changes. Prerequisites: T730 (mods read in place), T735.
Build identity: `wt/openkh-mods` at `36eaf619`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read
only.

Why it was not found: the mods folder took `.kh2mod` / `.zip` files and folders with a `mod.json` or `mod.yml`;
any other file was passed over without a word.

What the patch is (read from the file itself, kept outside Git): a ZIP whose top folder is the package it
changes (`kh2_first/`), then `original/` (empty here) and `remastered/<game path>/<picture name>` — 220 PNG
pictures for `menu/{fm,us,fr,gr,it,sp}/title.2ld`, plus 80 copies under a folder `menu/fm/title` that is no
game file. The installed `menu/us/title.2ld` names its twelve HD pictures `US_title_2ld0.png` ..
`US_title_2ld11.png` (checked with the `replacement_names` example), the same names the patch uses, so the
pictures match by name as a `.kh2mod`'s `files/remastered/...` already do.

## Changes

- `source/main/src/mods/pcpatch.rs` (new): a `.kh2pcpatch` read in place as a ZIP; `<kh2 package>/original/<path>`
  and `<kh2 package>/remastered/<path>/<picture>` become the same file and picture replacements a `.kh2mod`
  makes; another game's package folders and anything else are counted and named on the Mods screen. Name = the
  file's name; no logo.
- `source/main/src/mods.rs`: the scan takes `.kh2pcpatch`; the one mods test checks a synthetic patch (an HD
  picture, a file, another game's file left out).
- `source/data/src/mod_files.rs`: a mod's HD picture that is a PNG is cut at its `IEND` chunk. The patch's PNGs
  carry 0xCD padding to a multiple of 16 (131 of its 220 pictures), which the HD reader refused ("invalid PNG
  end or non-storage trailing data"); the first title run with the patch stopped there.
- `source/main/src/mods.rs`: the mods folder's note names OpenKH mods and `.kh2pcpatch` patches.
- `docs/mods.md`: a "PC patches" section.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib mods_folder` | PASS (1 test) |
| burba's patch in a mods folder, the sandbox title run unattended with the release launcher (`run-title.sh`, capture at tick 420): the log says "Mods on: HD Original Title Screen Steam Release (220 files replaced)", the run ends normally, and the title's art is the patch's (the original release's Sora alone) where the run with an empty mods folder shows the installed Final Mix art | PASS |
| The patch's other pictures (logo, menu text) looked at one by one | NOT RUN |
| A person at the controls | NOT RUN |

## Uncertainty

- Only the remastered half is in burba's patch; `original/` files go through the same path as a `.kh2mod`'s files.
- KHPCPatchManager's own reading of a patch was not run; the layout is read from the patch.

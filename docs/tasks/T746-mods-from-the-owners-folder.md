# T746 — The owner's mods folder: four published mods, why three did nothing, fixed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-20. burba, project thread 00:33Z: "so I put a few mods in the folder and the only one that
worked was the menu art one", then (22:36Z the day before) "it needs to work across all mods universally".
Branch `wt/openkh-mods`. Gate: none advanced; no game rule changes. Prerequisites: T745. Build identity:
`wt/openkh-mods` at `55c63bea`, package 0.1.2, Rust 1.99.0. Source: the owner's Steam KH2FM, read only.

The folder (`..\KH2FinalRewrite-mods\mods`, kept outside Git; copies in `%USERPROFILE%\kh2-mods-out\user-mods`):
`HD Original Title Screen Steam Release.kh2pcpatch`, `Chain CM.kh2pcpatch` (KHPCPatchManager), `Flowmotion And
Shotlock For KH2 V1.7.0 ...zip` and `Kingdom Hearts II FM - Terra and Aqua Ally ...zip` (OpenKH mods).

## What was wrong, mod by mod

- **Terra & Aqua Ally:** its `mod.yml` (564 KB) ends lines with a lone CR (old Mac). The YAML reader split only at
  LF, so the whole file was one line: the title swallowed everything and no asset was read (the log showed "Terra
  & Aqua AllyoriginalAuthor: Kité..." and 290 files in all). With that fixed it applies 4,900 files, and three
  more readers refused its files in turn:
  - its models (`obj/P_EX020.mdlx`, `P_EX030.mdlx`) carry 4x4 stand-in textures, smaller than a PS2 page; the
    texture decoder refused anything but whole pages;
  - its motion sets keep each animation's trigger list (an entry tagged `Aqua`, 10 bytes) just past the
    animation's own BAR; the game reads the set as one block and finds it there, the BAR reader refused it;
  - its HD pictures (`remastered/obj/P_EX020.mdlx/-0.dds` ..) were matched to the model's textures by the
    installed record's asset offset, which points into Donald's layout, not the mod's, so the party drew white.
- **Flowmotion & Shotlock:** its gameplay is `kh2-flowmotion-shotlock.dll`, loaded into the original exe; 61 of
  its 67 assets are the DLL and the data it loads. Only its item, command and message lists can apply here. Its
  `dll/` assets were being counted as game files.
- **Chain CM** and **HD Original Title Screen** already worked (T745): the field command menu and the title.

## Changes

- `source/data/src/yaml_subset.rs`: a lone CR ends a line (as YAML has it); `bdscript_write` the same.
- `source/main/src/mods/openkh.rs`: assets under `dll/` or named `*.dll` are named as never run.
- `source/main/src/mods.rs`: each enabled mod's warnings go to the log at start too.
- `source/data/src/model_texture_pixels.rs`: a texture that does not fill whole pages is uploaded and read back
  pixel by pixel with the same GS tables (`decode_partial_pages`); checked identical to the page path on whole
  pages of both depths with a throwaway test. The upload rectangle is assumed from the size, not read from the
  texture's transfer registers.
- `source/data/src/mod_files.rs`: a mod's BAR whose BAR entries reach past their own size has those sizes widened
  to cover what they point at, when the bytes are in the file (`widen_nested_bars`); `replaces()`.
- `source/data/src/bar.rs`: an entry running past the end keeps what is there instead of failing the archive (no
  installed archive has one).
- `source/data/src/replacement_payload.rs`, `model_texture_routing.rs`, `source/visual/src/room.rs`: the HD
  pictures of a file a mod replaces carry no position (-1) and go to the file's textures in order, the order the
  texture offsets are counted in (as a package rebuilt by a mod tool would place them).
- `source/visual/src/hud.rs`: a HUD HD picture that is not a whole multiple of its IMGD is resampled (bilinear) to
  the nearest one instead of refused (seen on `limit/us/goofy.bar` and `trinity.bar` with Terra & Aqua).

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p data -p visual -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib mods_folder`, `cargo test -p data --lib --locked` | PASS (1 + 1 tests) |
| Partial-page decoder equal to the page decoder on 128x64 and 256x128 8-bit, 128x128 and 256x256 4-bit (throwaway test, removed) | PASS |
| The four mods together, `area-hb04-n` room with the party tour (`run-room-cfg.sh`): log "Mods on: ... (5132 files replaced)", both party members loaded, captures show Terra and Aqua textured beside Sora, the party HUD faces are theirs, and the command menu is Chain CM's | PASS |
| Flowmotion & Shotlock's Flowmotion and Shotlock in play | Cannot apply: DLL |
| A person at the controls, Terra and Aqua fighting, limits | NOT RUN |

## Uncertainty

- Binding a replaced file's HD pictures in order matches OpenKH's offset order for models; for a replaced map or
  effect file it is assumed.
- Terra & Aqua's own DLL (KH2Moose) raises the game's memory limits for its bigger models; nothing here needs it.

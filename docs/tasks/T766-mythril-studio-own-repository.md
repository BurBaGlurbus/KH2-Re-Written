# T766 — Mythril Studio moves to its own repository; the mod system comes to main

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-22. Ask (owner, in the project thread): "make mythril studio its own github repo instead of
being attached to the rewrite. and i want you to strip anything that doesnt need to be in the repo for it"; then, on
the choice of where the game's mod support lives, "do whats recomended" (merge it into local main). Gate: none
advanced; rewrite design. Prerequisites: T729-T765. Build identity: local `main`, package 0.1.2, Rust 1.99.0.

## What moved

Mythril Studio (the mod maker, T742-T765) is now the private repository `Mythril-Studio`, in the folder beside this
checkout. It holds only the Studio: its window (was `source/main/src/creator_app.rs` and `creator_app/`, the
`KH2RWCreatorKit` program, `source/main/build.rs` and the Studio's logo and icons), the `kh2create` command with
what it shares with the window (was `source/creator/src/{kit,game,guide,moves,main}.rs`), `build-creator-tools.bat`
(now that repository's `build.bat`), `tools/Build-CreatorTools.ps1` and `docs/creator-kit.md`.

## What stays here, and why

The game reads what the Studio makes, so the reading side stays with the game:

- `source/creator`: a mod's recipes (`recipe`, `tables`, `look`, `import`), read by `main::mods::creator` when a mod
  loads. The Studio checks recipes with this same crate, so its checks and the game's loading cannot drift apart.
- `data::creations` and the writers, the mods folder (`main::mods`), the move runner and the test room's hooks
  (`KH2RW_EQUIP_CREATED`, `KH2RW_ENDLESS_SHADOW`, `KH2RW_PARTY`).
- Task records T736-T765 (history).

The Studio builds against this folder by path (`..\KH2FinalRewrite\source\...` in its `Cargo.toml`): `creator`,
`data`, `visual`, `effect`, `audio`, `validation` and the `kh2rw` library. Its Play starts the game built here
(`target\release\KH2RW Launcher.exe`, else `target\debug`). `world_map::effects` became `pub` for its preview.

## Branches brought to main

`wt/creator-tool` (T729-T730, T731-T735, T736-T765, fast-forward) and `wt/openkh-mods` (T745-T752, merged; only this
index conflicted). Main now has the whole mod system: `.kh2mod` files, OpenKH and `.kh2pcpatch` mods, and created
attacks, spells, items and moves.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main -p creator -p data --all-targets -- -D warnings` after the merge and the removal | PASS (first FAIL: the merge left `mods/pcpatch.rs` without the Kit's new `Mod` fields; fixed in the merge commit) |
| Mythril Studio against this folder: `cargo clippy -p studio -p kh2create --all-targets -- -D warnings`, its `.msp` round-trip test | PASS |
| Full test suite (by instruction) | NOT RUN |
| The merged launcher and the Studio's Play seen running by hand | NOT RUN |

Verdict: PASS for the rows marked so. Rebuild the launcher with `build.bat`: the one in `target\release` predates
this merge.

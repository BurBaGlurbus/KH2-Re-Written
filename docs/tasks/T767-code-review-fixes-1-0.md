# T767 — Code review fixes, version 1.0, Skate 3 removed

Owner Claude, 2026-11-24. Ask (owner, in the project thread): "fix all of the issues in the report, make sure game
is 1.0 version in codebase, and completely get rid of the skate 3 stuff in the rewrite, as if it was never there".
The report is the private 2026-11-25 code quality review (ignored `.local` folder; not in Git). Gate: none advanced;
restructuring only, rewrite design. Prerequisites: T650, T766. Build identity: local `main`, Rust 1.99.0.

Rule for every step: the game behaves as before. Steps that touch gameplay are compared with an unattended run before
and after (the T650 method); a step that cannot be shown neutral is stopped and reported, not guessed.

Other people's uncommitted edits were in the folder while this ran (the owner and another tool). They were left
alone; where a file this task had to change also held their edits, only this task's lines were committed (the index
was written from `HEAD` plus this task's change), and their edits stay uncommitted in the working tree.

## Stage 1: Skate 3 removed

Removed: the three crates under `source/extras/` (the disc reader, `skate-disc` and `skate-sim`) and the folder; the
`skate3` feature and every path behind it; `main::skate` (the J-key mode, the `Skate` resource `simulate` read, the
vgmstream download and the disc cache), `skate_hud.rs`/`.wgsl`, `skate_rig.rs`, `test_room/skate_view.rs`
(`SkatePlugins`, the board models, the ride's tick, camera and presentation); the launcher's quick start step "Locate
Skate 3", the Settings rows "Skate 3 physics" and "Stop using Skate 3", the tests screen's "Skate 3 ISO" row, the disc
browser and file picker, the ISO drop, and the `skate3_iso` setting; the J row of the controls guide and the debug
menu's Help; the workspace members, the comment about default members, the dev profiles and the `Cargo.lock` entries;
the build scripts' `-Skate3`/`--no-skate3` flags; the CI clippy/test steps with the feature; README, ARCHITECTURE,
CONTRIBUTING, AGENTS, CREDITS, the PR template, `.gitignore` and the guides (`docs/LINUX.md`, `docs/ANDROID.md`,
`docs/controls.md`, `docs/folder-guide.md`, `docs/release/provenance.md`, `tools/README.md`).

Kept, because they are the original game or serve it:

- KH2's own skateboard: `game/player/src/skateboard.rs`, `test_room/skateboard_room.rs`, the minigame crate, the
  Twilight Town skaters (`npcs.rs` `n_ex740_skate_r`), the trap names in `enemy/src/trap_table.rs`.
- The equipped Keyblade's model lookup (`keyblade_board::Keyblades`, now `keyblade_model.rs`): Drive forms and the
  room's Keyblade attack spheres use it. Its board-only code (`deck_transform` and its constants) is gone.
- `SoraRig` (now in `room_spawn.rs`) without the rider retarget: the game-over and menu poses use its skinning.
- `audio::Stream`/`set_stream`: cutscenes play through it.

The quick start is now two steps (folder, preload); finishing the preload step ends it as the Skate 3 step's Skip
did. `QUICK_START` stays 2, so someone who finished it is not asked again. An old settings file that still has
`skate3_iso` loads: the field is ignored (serde without `deny_unknown_fields`).

Left as history (not instructions): the task records, the published changelog sections, the perf measurement records
(`docs/perf/baseline.md`, `docs/perf/results.md` name the builds they measured), the reorganization log
(`docs/repo-reorganization-plan.md`), the research reference lists (`docs/research/references.md`,
`docs/research/tool-compatibility.md`) and the provenance line saying no Skate 3 code is copied.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main --all-targets` | PASS, no warnings |
| `cargo build -p main --bin KH2RW --locked` (dev) | PASS |
| Tours / tests | NOT RUN for this stage: the mode only ran after J was pressed, so the field's frames are unchanged |

## Stage 2: version 1.0

`[workspace.package] version` is `1.0.0` (was 0.1.2), so every crate, `Cargo.lock`'s workspace entries and the
Android APK's version name (read from `Cargo.toml` by `tools/Build-Android.ps1`; code 10000) say 1.0. No launcher,
title or settings screen prints the version, and no tracked guide states it. Dependency versions are unchanged. The
local, Git-ignored changelog (`changelog/CHANGELOG-0.1.6.md`) is titled `# 1.0`, and `CHANGELOG.md` names 1.0 as the
next update.

| Check | Result |
| --- | --- |
| `cargo build -p main --bin KH2RW --locked` (dev) | PASS (`main v1.0.0`) |

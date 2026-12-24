<h1 align="center">Finding and adding files</h1>

<p align="center">
  <b>Which file to open for the change you want to make.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <a href="README.md">Documentation</a> ·
  <b>Folder guide</b> ·
  <a href="CURRENT-STATE.md">Current state</a> ·
  <a href="milestones.md">Roadmap</a> ·
  <a href="controls.md">Controls</a> ·
  <a href="mods.md">Mods</a>
</p>

Start with the part of the game you want to change. These folders name what the
code does, so you do not need the task history to find it. This guide covers
editing the rewrite. To change the game without editing code, make a mod: a
`.kh2mod` file of replacement files the player turns on from the title screen
([mods.md](mods.md)).

## Choose a folder

| I want to change... | Start here |
|---|---|
| Movement, jumping or attacks | [source/game/player/src/lib.rs](../source/game/player/src/lib.rs) (the `Player` state), [controller/](../source/game/player/src/controller/) (`tick`, `locomotion`, `commands`, `reactions`, `hang`), [combat.rs](../source/game/player/src/combat.rs) |
| Abilities, growth, magic or forms | `source/game/player/src/abilities.rs`, `growth.rs`, `magic.rs`, `drive.rs`, `forms.rs` |
| Shadow, Dusk or Soldier behavior | `source/game/player/src/shadow.rs`, `dusk.rs`, `soldier.rs` |
| Room setup, exits or progress | [source/game/area/src/](../source/game/area/src/) |
| Walls and floors | [source/game/collision/src/lib.rs](../source/game/collision/src/lib.rs) |
| Cutscene timing and camera state | [source/game/event/src/](../source/game/event/src/) |
| Gummi Ship records and result rules | [source/game/gummi/src/](../source/game/gummi/src/) |
| The launcher window | [source/main/src/launcher.rs](../source/main/src/launcher.rs), [launcher/](../source/main/src/launcher/) |
| Mods: `.kh2mod` files, the title's Mods screen, replaced files | [source/main/src/mods.rs](../source/main/src/mods.rs), [mods/screen.rs](../source/main/src/mods/screen.rs), [source/data/src/mod_files.rs](../source/data/src/mod_files.rs), [zip_archive.rs](../source/data/src/zip_archive.rs); guide [mods.md](mods.md) |
| Code mods: the WebAssembly sandbox and host API, the field's hooks, the SDK | [source/code_mods/](../source/code_mods/), [source/main/src/mods/code.rs](../source/main/src/mods/code.rs), [test_room/mod_hooks.rs](../source/main/src/test_room/mod_hooks.rs), [modding/](../modding/); guide [modding/README.md](modding/README.md) |
| The crash log (`crash log.txt`) and the crash dialog | [source/crash_report/](../source/crash_report/), wired in [source/main/src/main.rs](../source/main/src/main.rs) |
| One window for every part, hand-overs and the loading screen | [source/main/src/host.rs](../source/main/src/host.rs), [loading_screen.rs](../source/main/src/loading_screen.rs) |
| The test room or debug menu | [source/main/src/test_room.rs](../source/main/src/test_room.rs) (module list), then `test_room/room_*.rs` by subject: `room_launch` (arguments, schedule), `room_load`, `room_spawn`, `room_state` (`Game`), `room_simulate`, `room_present`, `room_sound`, `room_hud`, `camp_menu`; [debug_menu.rs](../source/main/src/test_room/debug_menu.rs) |
| Pause menu, equipment or journal | [source/visual/src/pause_menu/](../source/visual/src/pause_menu/), [pause_menu.rs](../source/visual/src/pause_menu.rs) |
| HUD, gauges or level-up panels | `source/visual/src/hud.rs`, `gauge.rs`, `level_up.rs` |
| Rooms, scenery or 2D drawing | `source/visual/src/room.rs`, `scenery.rs`, `overlay.rs` |
| Keyboard/controller mapping | [source/visual/src/input.rs](../source/visual/src/input.rs), [controller.rs](../source/visual/src/controller.rs) |
| Particle/model effects | [source/visual/effect/src/](../source/visual/effect/src/) |
| Spell effects and the magic tour | `source/main/src/test_room/spell_fx.rs`, `magic_room.rs`, `magic_tour.rs` |
| Mixing and sound output (Windows waveOut, cpal elsewhere) | [source/audio/src/](../source/audio/src/) |
| Pre-rendered movies (Media Foundation decode) | [source/movie/src/](../source/movie/src/), cipher `source/data/src/movie_cipher.rs` |
| Theater, ending and story start | `source/main/src/theater.rs`, `ending.rs`, `story.rs`; list screen `source/visual/src/theater.rs` |
| Which sounds a scene requests | `source/visual/src/sound.rs`, `footsteps.rs` |
| Reading a game file format | [source/data/src/](../source/data/src/); descriptive model, motion, room and table prefixes |
| Supported-source checks | [validation/src/lib.rs](../validation/src/lib.rs) |
| Model/image viewers | [source/main/src/model_inspector.rs](../source/main/src/model_inspector.rs), [image_inspector.rs](../source/main/src/image_inspector.rs) (run inside the launcher) |
| Motion probes | [source/main/src/bin/](../source/main/src/bin/) |
| The Android app (test build so far) | [source/android/](../source/android/), [ANDROID.md](ANDROID.md) |
| Build/research scripts | [tools/README.md](../tools/README.md) |
| What has been verified | [tasks/README.md](tasks/README.md), [progress/README.md](progress/README.md) |

## A few Rust words

- A **package** is a buildable unit. Its `Cargo.toml` lists its name and dependencies.
- `src/` means source code. Rust files end in `.rs`; `.wgsl` files are graphics shaders.
- `lib.rs` lists shared modules. A **module** is a named part of the code.
- `main.rs` starts a program. Additional programs live in `src/bin/`.
- Tests usually live beside the code they check or in a nearby `tests.rs`.
- **HUD** means the display over the game, such as health and command menus.

Readers sometimes keep the original format name for research: BAR is a container,
ARD describes areas, ANB contains motion, PTYA contains player action parameters,
SCD holds sound and IMGD holds images. These are formats, not bundled game assets.

## Names for future work

Use familiar nouns: `player`, `enemy`, `camera`, `menu`, `effect`, `audio`.
Use lowercase folders and lowercase filenames with underscores between words:
`pause_menu`, `new_game.rs`, `level_up.rs`. Name the feature or purpose rather
than its implementation technique. Avoid owned package suffixes `_sim`, `_vm`,
`_out`, unexplained initials and catch-all `misc` or `utils` files. Established
format names and upstream package names may stay for research and attribution.

Keep rules in `source/game/`, presentation in `source/visual/`, effect execution in `source/visual/effect/`,
application wiring in `source/main/`, decoding in `source/data/`, validation in `validation/`, and
mixing/output in `source/audio/`. An effect-file reader belongs in `source/data/`, running that
effect belongs in `source/visual/effect/`, and drawing its output belongs in `source/visual/`.

Add a subfolder when several files form a clear feature. Add a package only when
working code needs an independently checked boundary. Do not scaffold empty
folders for future worlds or systems. Existing unfinished boundaries are listed
in [ARCHITECTURE.md](../ARCHITECTURE.md).

Move module declarations, imports, Cargo paths, asset/shader references, scripts,
ignore rules and current guides together. Run [the checks](../CONTRIBUTING.md#checks)
and record nontrivial work in `docs/tasks/`. Keep game data, manifests, saves and
captures in private storage outside the checkout.

## Names used by older records

Records through T128 retain the paths and commands actually used at the time.
Use these current names after `cargo ... -p`:

| Earlier name/path | Current package/path |
|---|---|
| `crates/windows_shell` | Programs: `source/main/` (`main`); shared display code: `source/visual/` (`visual`) |
| `crates/windows_shell/src/bin/kh2fm` | `source/main/src/`; launcher binary remains `KH2RW` |
| `windows_shell` smoke binary | `smoke` in package `main` (default run target) |
| `crates/player_sim` | `source/game/player` (`player`) |
| `crates/area_sim` | `source/game/area` (`area`) |
| `crates/field_collision` | `source/game/collision` (`collision`) |
| `crates/event_sim` | `source/game/event` (`event`) |
| `crates/effect_vm` | `effect` (`effect`) |
| `crates/audio_out` | `audio` (`audio`) |
| `crates/package_reader` | `data` (`data`) |
| `crates/source_identity` | `validation` (`validation`), scanner executable `validation.exe` |
| `main/`, `visual/`, `game/` (before T130) | `source/main/`, `source/visual/`, `source/game/` |
| `source/` validator folder (before T130) | `validation/` (package and executable `validation`) |

<details>
<summary><b>File renames (T130, same pattern as the display renames)</b></summary>

| Where | Old file | New file |
|---|---|---|
| `data` | `data/src/effect.rs` | `object_effect.rs` |
| `data` | `named.rs` | `path_lookup.rs` |
| `data` | `original.rs` | `original_payload.rs` |
| `data` | `plain.rs` | `unencrypted_payload.rs` |
| `data` | `replacement.rs` | `replacement_payload.rs` |
| `data` | `sequence.rs` | `sprite_sequence.rs` |
| `data` | `layout.rs` | `menu_layout.rs` |
| `data` | `event.rs` | `event_script.rs` |
| `data` | `preferences.rs` | `party_records.rs` |
| `data` | `probe.rs` | `probe_source.rs` |
| `visual` | `command.rs` | `field_command_menu.rs` |
| `visual` | `layout.rs` | `menu_screen.rs` |
| `visual` | `sprite.rs` | `sprite_player.rs` |
| `visual` | `fog.rs` | `area_fog.rs` |
| `main` | `test_room/kit.rs` | `character_kit.rs` |
| `player` | `physics.rs` | `actor_physics.rs` |
| `player` | `party.rs` | `party_members.rs` |
| `player` | `prize.rs` | `enemy_prizes.rs` |
| `player` | `wisdom.rs` | `wisdom_form.rs` |
| `player` | `limitform.rs` | `limit_form.rs` |
| `player` | `camera.rs` | `follow_camera.rs` |
| `event` | `camera.rs` | `event_camera.rs` |

Format and hardware names (BAR, ARD, PTYA, SCD, OGG, VIF, VPU, TEXA, OBJENTRY) are kept as file names.

</details>

<details>
<summary><b>Display module renames</b></summary>

| Old module | New module |
|---|---|
| `camp` | `pause_menu` |
| `pad` | `controller` |
| `bobs` | `scenery` |
| `footstep` | `footsteps` |
| `newgame` | `new_game` |
| `levelup` | `level_up` |
| `title_edits` | `title_banner` |
| `layout2d` | `layout` |
| `sprite2d` | `sprite` |
| `ui2d` | `overlay` (including its shader) |

</details>

The old `cargo run -p windows_shell --locked -- --frames 180` is now
`cargo run -p main --locked -- --frames 180`. Launch with
`cargo run -p main --bin KH2RW --locked`. Inspector and probe binary names remain
the same. Source manifests, private launch configurations and saves are unchanged.

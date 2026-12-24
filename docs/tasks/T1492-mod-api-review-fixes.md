# T1492 — The code mod API review's findings fixed; host API 1.13; an `assets` folder for a mod's own files

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1492 |
| **Gate** | none moved (mod hooks, the mod format and their docs are rewrite design; no rule of the original changes) |
| **Owner** | Claude (project thread; the owner's orders, 2026-12-20: after a review of the code mod API, "fix everything"; then ".kh2mods since they are just a zip essentially. when people add like new images or sounds it should go in a assets folder and sub folders for such stuff") |
| **Prerequisites** | T1064 (code mods), T1071 (format and host API versions), T1076 (the version rule: nothing removed or changed within major 1), T1300 (Shift+R), T1491 (host API 1.12) |
| **Build/source identity** | no installed-game run was made for this task: build, lint and unit level only, on the main checkout's local `main` from `6e247fb5`, with other threads' uncommitted work in the folder left out of every commit. |

Commits on local `main` (not pushed): `fce5edf5` (code bugs), `f657d9e9` (docs), `ae80c37d` (host API 1.13), `60850f02` (the `assets` folder), and the commit that adds this record, the changelog entries and the regenerated `FOR-AI.md`.

## What changed

### 1. Code bugs (`fce5edf5`)

1. `travel` refused world numbers from 0x20 up, so only 13 made worlds could be reached; it takes every world there is.
2. `log`, `hud_text`, `bind`, `world_find` and the needs and cache names cut a too-long text by bytes; a cut inside a multi-byte character turned the mod off. The cut goes back to the end of a whole character (`api::read_text`).
3. A mod that locked the debug menu and trapped left it locked until a reload: the lock is its mod's (`Host::owner`, `session`) and goes when that mod is turned off.
4. One `players` mod turning off cleared the other players and the duel of every mod: they go when the mod that last changed them stops, or when no mod that may show them is left.

With the 1.13 commit: a `title_continue` ask from a mod that does not hold the title is dropped (it had waited and fired later), a number setting's `min` may be below 0, and six functions listed in `ADDED` under the wrong minor (`attack_sphere`, `model_show`, `model_bounds`, `player_weapon_model`, `player_hide_weapon`, `hud_hide`) are listed under 1.1, where they came in (the table only feeds `mod_compat_check`'s "write a newer api" note).

### 2. Docs brought in line with the code (`f657d9e9`, and the reference in `ae80c37d`)

`api-reference.md` gained "Return values" (what success looks like for each family of functions, what text that is not UTF-8 does), "Several mods at once", every count in "Limits", the functions that sit in a group their name does not suggest, and a current "Not in v1". The design page, compatibility page, tutorial, testing, publishing, cookbook, schema, the SDK's and the template's notes were corrected where they had fallen behind (which screens a mod runs on, when `kh2_stop` runs, the version rule, the settings option kinds, the title row). The cookbook's recipes were compiled against the SDK for `wasm32-unknown-unknown`.

Findings of the review that were checked and found wrong, so nothing was changed: the project file is `.mspproj` in the game, Mythril Studio and the docs alike; "the sandbox title" is the right name; `deck_party`'s `-3` was documented; the late-tick grace on the design page was right.

### 3. Host API 1.13 (`ae80c37d`, `60850f02`): 26 functions

`HOST_API` and the SDK's `API_MINOR` are 13. Every function is in `FUNCTIONS`, `ADDED`, the linker (`api::added_1_13`), `modding/sdk/src/sys.rs`, an SDK wrapper and the reference.

| Group | Functions | Notes |
| --- | --- | --- |
| core | `api_minor`, `game_version` | a game older than 1.13 has neither, so a mod cannot use them to detect such a game |
| core | `asset_count`, `asset_name`, `asset_size`, `asset_read` | the mod's own `assets/` folder, read only (part 4) |
| `input` | `pad_count`, `pad_state`, `pad_rumble`, `text_typed` | each gamepad on its own; rumble up to 600 ticks, 4 a tick; typed text up to 64 characters a tick |
| `hud` | `hud_text_size`, `texture_load`, `texture_asset` | the size the mod's text face draws at; a texture of a `.png` or `.dds` |
| `sound` | `sound_play_at`, `sound_asset` | gain and pan by the game's rule for placed sounds, taken once at the start |
| `enemies` | `enemy_state`, `lock_target` | motion, act, ticks in it, flags (targetable, brought by a mod) |
| `spawn` | `enemy_set_hp`, `enemy_move`, `enemy_remove` | `enemy_remove` only takes out an enemy a mod brought; the area's own are defeated with `enemy_set_hp(id, 0)` |
| `save` | `player_stats`, `equipment`, `drive_gauge_fill` | read Sora's numbers and what he wears |
| `settings` | `settings_value`, `settings_set` | the mod's own options only |
| `models` | `effect_play` | one of the game's system effects at a place |

`field_state` gained bit 4 (a story scene is playing). Events 15 to 22 are new: scene, Drive form, level up, lock-on (told by comparing two ticks, `test_room/mod_state.rs`), magic cast, item used, chest opened, reaction command used (pushed where the game does each).

Game side: `test_room/mod_state.rs` (new) reads the scene, lock-on target, stats and equipment, measures text and applies a mod's enemy changes and effects; `mod_hooks.rs` fills the snapshot and collects the requests on and off the field.

### 4. The `assets` folder (`60850f02`)

A mod's own new files live in `assets/` at the top of the mod (folder, `.kh2mod` or `.mspproj` alike), in subfolders by kind: `assets/images`, `assets/sounds`, `assets/models`, `assets/fonts`, `assets/data`. `files/` stays for replacements of the game's files and `create/` for recipes. It is an addition to mod format 1, not a new format.

1. **How mods brought files before.** A code mod compiled them into its module (`include_bytes!`) or read them from a `need` or its cache; there was no host function for the mod's own packed files. `mod.json`'s `logo` and the `create/` recipes (a made world's picture, an item's, character's or enemy's model, texture animation frames, a scene's motions) name a file by its whole path from the mod's top. That lookup takes any path, so a file under `assets/` is already named as `assets/models/x.glb`, and every older path goes on working. No reader had to change.
2. **Reading the folder** (`main::mods`): a mod read from the mods folder lists its files under `assets/` (`Mod::assets`, path from below the folder; a `README` note and dot names left out) and hands them to its code (`ModStart::assets`).
3. **Host functions**: `asset_count`, `asset_name`, `asset_size`, `asset_read` need no permission (they are the mod's own bytes); `texture_asset` and `texture_load` are `hud`, `sound_asset` is `sound`. A path is only looked up among the files the game listed in the mod's own `assets/`, so no other file can be named; an empty path, one over 260 bytes, with a `:`, starting at a root, or with a `.` or `..` part is `-1`. One file is at most 64 MiB and no more than the mod's memory limit; a picture file 16 MiB and 2048 a side (the texture limits); a sound the clip limits. Pictures are decoded by `data::hd_image` (PNG of 8 bits a channel, DDS as mods make them).
4. **SDK**: `assets::{count, name, list, size, read_at, read, text}`, `hud::Texture::{load, from_asset}`, `sound::Sound::from_asset`.
5. **Shift+R**: a code mod's digest counts its assets, so a changed asset starts the code mods again. For a mod with no `create/` recipes the assets no longer count as "its files changed", so the room is not entered again for them.
6. **Kit and tools**: `pack.ps1` and `pack.sh` put `assets/` (and `create/`, which they had left out) in the `.kh2mod`; `modding/template/code-mod` and `docs/mod-template` have `assets/images` and `assets/sounds` with a note in each; `mod_compat_check` counts a mod's assets by kind and notes a file in `images` or `sounds` the game could not decode by its ending.
7. **Docs**: `docs/mods.md` (the layout and an "assets" section), the mods folder's own note, `docs/modding` (README, tutorial, publishing, compatibility, schema, design page, the reference's "The mod's own files" section, cookbook recipes for a picture, a sound and a data file).

Mythril Studio was not edited. What it needs: write a project's imported pictures, sounds and models under `assets/images`, `assets/sounds` and `assets/models` and name them by that path in its recipes and `mod.json`; go on reading older projects' paths as they are (the game does); show the `assets` folder in its Explorer.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- a_mod_reads_its_own_assets sdk_matches_host_api enemy_state_and_changes travel_takes a_long_text a_trapped_mod settings_problems` | PASS (7) |
| `cargo build -p main --locked`; `cargo check -p code_mods -p main --examples --locked` | PASS |
| `cargo fmt -p code_mods -p main --check` | PASS for this change's files (`summon.rs` is another thread's) |
| `cargo clippy -p code_mods -p main --all-targets --locked --no-deps -- -D warnings` | `code_mods` clean; `main` stops on four lints in files this change does not touch (`boss.rs:59`, `party_bodies.rs:257`, `reaction_command.rs:570`, `world_map/made.rs:222`) |
| The kit (`modding/`): `cargo build --locked`, `cargo fmt --all --check`, `cargo clippy --locked -- -D warnings` for `wasm32-unknown-unknown` (SDK, template, both examples) | PASS |
| `pack.ps1 template/code-mod` with a test picture in `assets/images`, then `mod_compat_check` on the `.kh2mod` | PASS: the picture is in the archive and counted ("assets: 1 file (1 in images)"), the notes are not counted, the code links |
| `mod_compat_check` on a made-up folder mod with `assets/` (a PNG logo named by `assets/images/logo.png`, a `.jpg`, an `.ogg`, a data file, a README), read as a folder, a `.kh2mod` and a `.mspproj` | PASS: 4 assets counted three times, the `.jpg` noted, the logo found |
| The full test suite | NOT RUN (the project's rule: targeted tests only) |
| Any of host API 1.13 in a running game: rumble, typed text, text size, a placed sound, enemy changes, effects, the eight events, stats and equipment, `settings_set`, `field_state` bit 4, an asset read, `texture_asset`, `sound_asset` | NOT RUN |
| `travel` to a made world numbered 32 or more in a running game; Shift+R after an asset changed | NOT RUN |

## Uncertainty

- Nothing here ran in the game. The unit tests drive the host functions on made snapshots; the game side (`mod_state.rs`, the event pushes, the pad and text readers) is checked by the compiler only.
- `hud_text_size` measures with the font the mods' text is drawn with (`launcher::paint`); a draw at a size the HUD rounds differently could be a pixel off.
- `sound_play_at` takes the camera once, at the start; a long sound does not follow.
- A DDS with mip levels gives its largest level only. A 16-bit PNG is refused (the HD picture reader's rule).
- `kh2_stop` can be given a tick's one 250 ms extension. It is written down as it is; whether it was meant is not known.
- The reference's `players_seat` text (Riku, Kairi and Roxas bodies) may be behind T1491, which made every seat Sora. Not verified, not changed.

## Left open (each needs engine work past this task)

A clip rectangle for the mod's HUD (the HUD pass has no scissor); drawing with the game's own font (a sprite font with its own letter codes); a free-text settings option (the camp menu has no text entry); the game's music; a texture swapped on a shown model; a "the game was saved" event (no one place saves); spell and Drive form levels and the party members' numbers; a placed sound that follows something; a model or a font of the mod's own loaded by the game from `assets/`. By the owner's design and not to be done: talk between mods, and `net` beyond the player's own network.

## Verdict

PASS at build, lint and unit level for the fixes, host API 1.13 and the `assets` folder. NOT RUN in the game.

## Next

One run of a small test mod in the game that calls each 1.13 function and logs each new event, with a picture and a sound loaded from its `assets` folder; then the Studio side of the `assets` layout.

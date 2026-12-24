# T1076: code mod host API 1.3 (burba's twelve answers)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1076 |
| **Gate** | none (modding kit; no gameplay gate moves) |
| **Owner** | Claude, for burba (project thread, 2026-11-29: "1B, 2A, 3A, 4A, 5A, 6A, 7A, 8B, 9A, 10B, 11A, 12A", the answers to the T1075 questions) |
| **Prerequisites** | T1064, T1071, T1073, T1074, T1075 |
| **Build / source identity** | local `main` from `7509e66f`, Rust toolchain pinned by the repo, Windows MSVC. The game run used the selected install through the test room's launch files, validated by the room run as always. |

## What each answer became

| Answer | Change | Commit |
| --- | --- | --- |
| 11A | Only another major version refuses a mod; a newer minor (mod.json `"api"` or the SDK's `kh2_api`) runs while every imported function is there, with a warning | `ad25adf9` |
| 1B | `sound_game(name, ..)`, `sound_game_name(i)`: 16 named se000 system sounds | `59e44a14` |
| 5A | `mouse_position` (on the HUD canvas), `mouse_wheel`; clicks stay key codes 91-93 | `7a13274d` |
| 6A | Settings option `"kind": "key"`: Decide waits for the next key/mouse/pad press (Escape keeps the old); SDK `settings::key_down/key_pressed` | `956d32d5` |
| 4A | `mesh_show` flag 2: lit by the area's light under the mesh (actor_light), per draw | `892a2f6f` |
| 9A | Event kind 7 `HIT`: damage, struck, striker (enemy id / Sora / party member / a mod's attack), where, guarded; from the battle code where hits land | `2e4c58bc` |
| 3A | `model_play(name, matrix, motion, time, flags)` (loop, lit), `model_motion_length`: a game model in its own `.mset` motion, GPU-skinned | `64ff6806` |
| 2A | `sound_load(file, loop)`: `.wav` (8/16/24/32-bit, float) or `.ogg` (data::ogg + lewton, the game's own Vorbis path) | `0ec05aab` |
| 10B, 12A | Mods made for 1.3 are ticked on every screen (host-wide tick while no field part runs); `screen()` says which; off the field their draws/plays are left out and what they make waits for the field. No network or mod-to-mod, documented as by design | `ac593168` |
| 8B | Group `save`: munny, items, ability slots, Drive gauge, story flags read and changed (only while the field runs, applied after the tick, logged); the Mods screen warns | `db4adc7c` |
| 7A | Group `spawn`: `enemy_kind_count/name`, `enemy_spawn(kind, x, y, z, yaw)` through the enemy gallery as an area's spawn points | `57477b92` |
| — | clippy `type_complexity` | `a125da84` |

Host API is 1.3 (`HOST_API`, SDK `API_MINOR` 3, every new function in `api::ADDED` with
minor 3). Docs: api-reference, compatibility, code-mods-design, cookbook (a recipe for
each), schema, FOR-AI regenerated.

## Follow-ups (burba, 2026-11-29: "1, 2 yes")

| Item | Change | Commit |
| --- | --- | --- |
| 1 | The field's HUD/sound presentation is shared (`present_mods`); a host-wide `present_outside` draws 1.3 mods' HUD over the title screen and the world map (hidden under the Game Settings overlay and loads) and plays their clips and stream on an output of its own at the settings' volumes. Textures and clips made anywhere are known host-wide. Other screens stay run-only; models, meshes, the game's sounds by name and control stay field-only | `b0804e4c` |
| 2 | `item_name`, `item_find`, `item_kind` (core, 1.3): the game's item names (abilities are items) read once from the install (`03system.bin` item table, `msg/us/sys.bar`), never stored in the repo; SDK `names` module. Story flags have no names in the game's data, so none are given | `aad40015` |

Checks for these: title run with a capture (the probe's panel and text drawn, its beep
started), world map run (the panel drawn over the map), unit test `item_names_and_find`,
a room run reading 533 names (`Potion` = 1, Sora's first abilities named), clippy on
`main` and `code_mods`.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods` for each item's test (`newer_minor_runs_missing_function_refused`, `game_sounds_by_name`, `mouse_position_and_wheel`, `key_settings` + the settings tests, `mesh_create_show_delete`, `hit_event_fields`, `model_play_and_motion_length`, `sound_load_wav`, `screen_and_requests_kept_for_the_field`, `save_reads_and_changes`, `enemy_spawn_kinds`) and `sdk_matches_host_api` after each | PASS |
| `cargo clippy -p code_mods --tests -D warnings`, `cargo clippy -p main --lib -D warnings` | PASS (after `a125da84`) |
| `cargo check -p main` after each item; `cargo build --release -p main`; `tools/Build-Launcher.ps1` | PASS |
| SDK: examples, template, and every cookbook recipe compiled as a scratch mod (wasm32, release) | PASS |
| `mod_compat_check` on `modding/samples`, both examples, a 1.3 probe mod, the Skate 3 builds | PASS (all as expected) |
| Room run (test room, 600 ticks) with a 1.3 probe mod outside the repo | PASS: 16 game sounds, screen Loading then Field, munny/items/Drive/abilities read, munny and Drive set and read back, `decide` played, HIT events (Sora on the room's Shadow), model read; spawn made (no AI in the arena, as expected) |
| Area run (tt05 config, `KH2RW_AREA_ENEMIES=1`, 700 ticks) | PASS: story flag read, the spawned enemy got its AI, hit Sora and was hit (HIT events both ways) |
| Title run with the probe | PASS: ticked on the title, `screen` = Title |
| Ogg Vorbis file through `sound_load` | NOT RUN (no Vorbis file or encoder on this PC) |
| Key option in the camp menu by hand; lit mesh and played model looked at in a picture; a guard HIT | NOT RUN |
| Full test suite, fmt over the whole workspace | NOT RUN (project rule: only the tests that cover the change; changed files formatted with rustfmt) |

## Uncertainty

- Ogg Vorbis decoding is not run on a real file (no Vorbis file or encoder on this PC);
  the code is the game's own path for its banks.
- Off the field the mods' HUD, models and sound are not shown or played; drawing there
  would need the field's presenters in every part.
- The `save` and `spawn` groups use the game's numbers (item, ability, flag numbers,
  model names) without names.
- A spawned enemy gets its AI from `area_enemies` (on in the game's sandbox, a boss
  fight or with `KH2RW_AREA_ENEMIES`), so the test room's arena (no area) gives it none.
- The probe's first kind (`M_EX780_HB`) has no motion 0 in its `.mset`: `model_play`
  then stands it in its bind pose and `model_motion_length` says `-4`, as documented.

## Verdict

PASS at unit, build and short-run level for the API as specified above. Not a gameplay
gate; the NOT RUN rows stay open.

## Next

Off-field drawing and sound for mods, if burba wants them; names for item/ability/flag
numbers in the SDK.

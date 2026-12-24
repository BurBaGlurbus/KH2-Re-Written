# T1493 — Host API 1.13 run in the game with a test mod, and host API 1.14

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1493 |
| **Gate** | none moved (mod hooks, the mod format and their docs are rewrite design; no rule of the original changes) |
| **Owner** | Claude (project thread; the owner's order "fix everything" after the code mod API review, 2026-12-20, and the follow-up brief the project's assistant wrote from the owner's question "anythign else that could be added or changed and fixed within the new api") |
| **Prerequisites** | T1492 (host API 1.13 and the `assets` folder, which had no in-game run), T1064, T1076, T1300 |
| **Build/source identity** | the main checkout's local `main` from `3235e11d`, debug build of `KH2RW.exe`, with other threads' uncommitted work in the folder left out of the commits. Every game run validated the selected Steam source against `source-manifest-02.json` at its start (the room and title programs refuse to run otherwise). Runs were unattended (`room … --<tour>`, `title … --autoplay`), with `KH2RW_MODS_DIR` pointed at a scratch folder outside the checkout so the owner's mods and choices were not touched. |

Stage A of the follow-up: prove what 1.13 added. Stages B to D (host API 1.14, 44 functions and three events) have their own sections below. Stages B to D were built on the brief the project's assistant wrote from the owner's question, not on an order in the owner's own words; each stage's report said so.

## What was made

1. **`modding/examples/api-tour`** (Apache-2.0, no game files): a code mod that calls every function 1.13 added, listens for events 15 to 22, loads a picture, a sound and a text from its own `assets/` (made by `make_assets.py`: an 8 × 8 PNG, a 0.1 s beep, 17 bytes of text), and writes one line a function to the log (`tour: <name>: PASS | FAIL | SEEN …`) and to a HUD list (F8 hides it). A summary line every 600 ticks names what failed and what still waits for the game to do something.
2. **Four module-level tests** on a real wasm module with synthetic bytes, for groups that had none: `net_loopback_send_and_receive`, `players_seat_slots_and_duel` (seats, show and hide, a duel's set, hit with no blows, take, tally), `world_find_by_code_and_made_name`, and argument checks added to `travel_takes…`; and `a_picture_s_size_is_told_from_its_header`.
3. **A second read of the 1.13 code** by a review agent, each finding checked against the code before it was acted on.

## What the game runs showed

Nineteen runs. `r3`/`r18` are the fullest: 25 lines pass, none fail.

| Run | Seen |
| --- | --- |
| title (`title … --autoplay`) | the mod starts and ticks on the title; version, assets, texture, sound, text size, pad and typed-text calls pass; field calls wait (no field) |
| arena, `--enemy-combat-tour` | `enemy_state`, `enemy_set_hp`, `enemy_move`, `lock_target`, `enemy_remove` refused on the room's own enemy, lock-on events |
| arena, `--party-items-tour`, `--growth-tour`, `--magic-tour`, `--limit-form-tour` | events item used (Megalixir), level up (1 to 8), magic cast, Drive form (3), **reaction command used** (684) |
| arena, `--party-camp-tour` | the mod ticks through the camp menu (4,253 ticks), nothing fails |
| Hollow Bastion area (`area-hb04-n.json --autoplay`, `KH2RW_AREA_ENEMIES=1`) | everything above in one run, plus a spawned enemy listed and removed (`enemy_remove` of a mod's own), scene event (an event began and ended), `field_state` bit 4, `player_stats`, `equipment`, `sound_play_at`, `effect_play`, `pad_rumble` (no pad: `-2`), `settings_value` / `settings_set`, `drive_gauge_fill` |
| reload (`KH2RW_MODS_RELOAD_AT`, folder mod, `assets/images/ring.png` rewritten at 12 s) | "Mods reloaded (Shift+R): 1 applied … API Tour: its code started again", and the mod's start lines a second time |
| travel to a made world numbered 32 (scratch mods: 13 empty made worlds before a real one, and a mod that calls `travel(32, 2, 0)`; `KH2RW_CHAIN=1`) | `world_find` gives 32, the field starts again in world 32 area 2, the mod hears "area changed to world 32" and reads its place there |

Not seen in any run: **event 21, chest opened** (the `--chest-tour` opens no chest in the three configs tried, with or without a mod, so its hook was not reached; the hook is one line in `chest.rs` beside the game's own `chest_open` log line), **the talk form of event 15** (`--npc-tour` ended before a talk in the config tried; the event form was seen), a gamepad (`pad_state` and a rumble that is felt: no pad on the test PC's run), typed text arriving, and anything by hand.

## What was wrong and is fixed

Host API 1.13 existed only in commits on this PC, so these were fixed in place rather than as new functions.

1. **False "ran past its time" marks.** The watchdog thread counts milliseconds it slept, in bursts; ticks of 0.3 to 0.5 ms were marked late, and three marks in 600 ticks turn a mod off. The deadline callback now reads the clock and goes on when the call's time is not spent (`Host::call_started`, `call_allowed`). After the fix a 6,600-tick run had two marks, both real 19 to 20 ms ticks while the PC was loading something else.
2. `hud_text_size` answered nothing in `kh2_init` (no snapshot yet): the measure comes with the mod's start (`ModStart::measure`).
3. `texture_load` / `texture_asset` decoded a picture before refusing one over 2,048 a side: the size is read from the PNG or DDS header first (`api::picture_size`).
4. `settings_set` wrote the settings file on every call: once after the tick (`Values::set_later`, `keep`).
5. Shift+R missed a changed asset for an OpenKH mod's `assets/` and for a `.kh2mod` one folder in; `assets_of` left out any file starting with `readme` (so `readme_art.png` too): only a `readme` note now.
6. The mods folder's scan read the game's own `mod-settings` folder as a broken mod when the data folder is the mods folder (`KH2RW_MODS_DIR`); it is passed over, as `mod-cache` is.
7. `enemy_set_hp` raised "hit dealt" for every mod; `enemy_move` moved a defeated enemy; `enemy_remove` answered `-1` before `-2` off the field; an asset path cut inside a character could slip under the length limit; a read at an asset's end unpacked it again; the SDK's `assets::read` allocated before the host said the file is too big.
8. Docs: `kh2_stop` may get the one 250 ms extension (350 ms at most); `players_seat` text matches the code (each seat is Sora recoloured); `settings_set` is not rounded to `step`; `enemy_set_hp(0)` does nothing to an enemy that cannot be targeted; a room's sound range of 560 or less counts as none; the test room's arena gives a mod's spawned enemy no AI; `docs/modding/testing.md` gained "The API tour" and the unattended-run aids (`KH2RW_MODS_RELOAD_AT`, `KH2RW_CHAIN`).

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- net_loopback players_seat_slots world_find_by travel_takes a_picture_s_size faults_turn settings_ a_mod_reads` | PASS (11 in three runs) |
| `cargo build -p main --locked`; `cargo fmt -p code_mods -p main --check` | PASS |
| `cargo clippy -p code_mods --all-targets --locked --no-deps -- -D warnings` | PASS |
| `cargo clippy -p main --locked --no-deps -- -D warnings` | stops on the same four lints in files this change does not touch (`boss.rs:59`, `party_bodies.rs:257`, `reaction_command.rs:570`, `world_map/made.rs:222`) |
| The kit: `cargo clippy -p api-tour --locked -- -D warnings`, `pack.ps1 examples/api-tour` | PASS |
| The game runs in the table above | PASS for what the table lists |
| Event 21 (chest opened), a talk's scene event, a real gamepad, typed text, anything by hand | NOT RUN |
| The full test suite | NOT RUN (the project's rule: targeted tests only) |

## Evidence

Run logs and the scratch mods are outside the checkout, in the session's scratch folder (not kept). The tour's lines can be made again with the recipe in `docs/modding/testing.md` ("The API tour").

## Uncertainty

- `net_loopback_send_and_receive` binds a UDP port on this PC; Windows may ask once whether to let the test program through the firewall. The test passes either way (loopback).
- The 19 to 20 ms ticks are measured by the wall clock, so a busy PC can still mark a tick late; three in 600 ticks would turn a mod off as before.
- `player_stats` reads 0 for Strength, Magic, Defense and the HP maximum (and −1 for EXP) in the two Twilight Town test configs tried, which have no `enemy` section and so start no battle part; the engine keeps those numbers only with it (`gear.rs`, `room_launch::enemy_setup`). The reference says so. Whether a room reached by playing can start that way was not checked.

## Stage B — host API 1.14: the rest of the `assets` folder

Commits `4ce6191c`, `22578df0`. Sixteen functions.

- **Models** (`models`): `model_asset` reads a `.glb` / `.gltf`, or the game's `.mdlx` with the `.mset` beside it, from the mod's `assets/models/`; `model_asset_bounds`, `model_asset_show`, `model_asset_play`, `model_asset_pose`, `model_asset_motion_ticks` draw and move it as the game-model functions do; `model_texture` and `model_asset_texture` put one of the mod's textures on a shown model.
- **Fonts** (`hud`): `font_asset` (a `.ttf` / `.otf` from `assets/fonts/`), `hud_text_font`, `hud_text_font_size`.
- **Music** (`sound`): `music_play` (the mod's clip), `music_play_game` (one of the game's tracks), `music_stop`, `music_pause`, `game_music_hold` (the field's music held and given back).
- The API Tour gained a gem (`.glb`) and a dot font made by `make_assets.py`, and a line a function.

Game runs (Hollow Bastion area, unattended): the gem turns beside Sora and the game's skateboard on his other side, the ring picture shows on both, a line is drawn in the mod's font, the field's music is held while the mod's hum and then a game track play, and is given back. Found on the way: a texture put on a model part with no texture coordinates drew grey, so `model_texture` places only on textured parts (the reference says so).

## Stage C — host API 1.14: the HUD

Commits `44ec145f`, `97909089`. Eight functions: `hud_game_text`, `hud_game_text_size` (the game's own font, with the letters the camp menu's font has), `hud_icon` (the game's icon sheet by number), `hud_pad_icon` and `hud_pad_kind` (a button's picture as the pad in use shows it, from the exe's prompt table), `item_icon`, `hud_clip`, `hud_clip_clear`.

Game runs: the tour's box at the bottom of the screen shows a running line in the game's font cut at the box's edges, a Potion's icon, the face buttons as an Xbox, a PlayStation and a generic pad show them, and a red bar cut at the edge; pixels outside the box are the background. 42 lines pass, none fail. Found on the way: the font sheet's texels are at half brightness, so white text drew grey (127); the draw multiplies by 255/128 (253 after). The reference said 256 texts a tick for the mod's font; the limit is 200 for all text functions together, and the reference now says that.

Skipped: the command menu's own pictures (no numbered table a mod could name), the game's font and icons outside a field, nested clips.

## Stage D — host API 1.14: game state

Commits `21cebf4d`, `7f734625`. Twenty functions and three events.

| Group | Added |
| --- | --- |
| `save` | `magic_level`, `magic_level_set` (as the debug menu's Magic page sets it), `form_state`, `summon_state` (both read only) |
| `party` | `party_stats` (Strength, Magic, Defense), `party_set_hp`, `party_set_mp` |
| `world` | `npc_count`, `npc_state`, `npc_name`, `chest_count`, `chest_state`, `prize_count`, `prize_state` (read only) |
| `spawn` | `prize_drop` (orbs, kinds 0 to 8, by the game's own `Orb::spawn`) |
| `sound` | `sound_move`, `sound_follow` (Sora, an enemy, a party member; placed again each field tick) |
| `input` | `touch_count`, `touch_state` |
| `players` | `players_version` (the three private format tags as one number) |
| events | 23 a save was made, 24 a talk with one of the room's people began, 25 a menu came up or went away, with which |

The Mods screen's words for `world`, `save`, `spawn` and `party` name the new things. No new permission group: reads of the room went to `world`, the orb drop to `spawn`.

Game runs (unattended, the tour mod): Hollow Bastion area: 54 lines pass, none fail; six spell levels read, Fire set 3 → 2 and back (`mod_save` log lines), a member's HP set 18 → 17 (`party_mod_op`), two orbs dropped and gathered (`mod_prize`, then the game's `prize` lines), a hum following an enemy, `players_version` 0x060401, event 25 with the camp menu. Twilight Town (`area-tt06-s`, `story-tt07-97`): the townspeople listed by name with their talk numbers; event 24 (talk 1156, world 2, area 7) when the tour talked to the Accessory Shop owner. Pride Lands chest room (`area-lk05-chest`): five closed chests listed with their items.

Left out, and why:

- **A free-text setting.** Every setting value is a whole number from the settings file through the API to the camp page and the Mods screen; the camp menu has no screen to type on; a pad or phone player could not fill one in. `text_typed` and the cache folder already give a mod text of its own. The reference's "Not in v1" says so.
- **Setting a Drive form's or the summons' level.** No one call in the rewrite sets a level together with what the game gives with it.
- **A party member's level.** Kept only in the save's record, not on the member in the field.
- **Placing or removing people and chests.** The room's script, the story's flags and the save's chest bits each hold a part.
- **Item boxes as dropped prizes.** Orbs only; `item_set` gives an item.

## Checks, stages B to D

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- the_game_state sdk_matches the_game_font` (and `the_assets_folder` at stage C) | PASS |
| `cargo fmt -p code_mods -p main --check`; the kit's `cargo fmt --all --check` | PASS |
| `cargo clippy -p code_mods --all-targets --locked --no-deps -- -D warnings`; the kit's `cargo clippy -p kh2mod -p api-tour --locked -- -D warnings` | PASS |
| `cargo clippy -p main --locked --no-deps -- -D warnings` | stops on the same four older lints as stage A, none in files of this task |
| `cargo build -p main --locked` | PASS |
| The game runs named in each stage | PASS for what each lists |
| Event 23 (a save made) | NOT RUN: the game's own `--save-point-tour` wrote no save on this build in three tries (with and without the mod, saves sent to a scratch folder by `KH2RW_SAVE_DIR`), so no run made one. The event reads the counter that tour's verdict reads |
| Touch (`touch_count`, `touch_state`) | NOT RUN: no touch screen on the test PC, no phone run |
| Menus other than the camp menu in event 25; a real gamepad's button pictures; other languages' fonts; ultrawide; anything by hand | NOT RUN |
| The full test suite | NOT RUN (the project's rule) |

## Uncertainty, stages B to D

- `form_state`'s EXP is the number the rewrite's form record keeps; whether it counts toward the next level or in all was not checked against the installed game.
- `prize_drop` gives orbs the room's own random numbers for their first hop, so a mod's drops move the room's later random picks, as an enemy's drops do.
- `sound_follow` places a voice once a field tick; a fast-moving target heard close by may step rather than glide.
- The talk event comes from the townspeople's talk path only; a talk a story event starts on its own gives event 15 and not 24.

## Verdict

PASS for stages A to D as scoped above; the NOT RUN rows stay open.

## Next

Mythril Studio (its own repository, not edited here) lists host functions and events for mod makers: it needs the 44 names of 1.14 and events 23 to 25. A hand pass with a controller and a phone build for touch. The save point tour's own failure on this build (no save written) is a separate fault to look at.

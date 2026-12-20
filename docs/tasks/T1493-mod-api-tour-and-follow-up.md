# T1493 — Host API 1.13 run in the game with a test mod; what the runs found, fixed

- **ID:** T1493
- **Gate:** none moved (mod hooks, the mod format and their docs are rewrite design; no rule of the original changes)
- **Owner:** Claude (project thread; the owner's order "fix everything" after the code mod API review, 2026-12-20, and the follow-up brief the project's assistant wrote from the owner's question "anythign else that could be added or changed and fixed within the new api")
- **Prerequisites:** T1492 (host API 1.13 and the `assets` folder, which had no in-game run), T1064, T1076, T1300
- **Build/source identity:** the main checkout's local `main` from `3235e11d`, debug build of `KH2RW.exe`, with other threads' uncommitted work in the folder left out of the commits. Every game run validated the selected Steam source against `source-manifest-02.json` at its start (the room and title programs refuse to run otherwise). Runs were unattended (`room … --<tour>`, `title … --autoplay`), with `KH2RW_MODS_DIR` pointed at a scratch folder outside the checkout so the owner's mods and choices were not touched.

Stage A of the follow-up: prove what 1.13 added. Stages B to D (host API 1.14) get their own sections below as they land.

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

## Verdict

PASS for Stage A as scoped above; the NOT RUN rows stay open.

## Next

Host API 1.14: the rest of the `assets` folder (models, fonts, music, a texture swap), HUD (the game's font and icons, a clip rectangle), more game state.

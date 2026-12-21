# T1510 — Host API 1.15 and up: what else a code mod can ask of the game

- **ID:** T1510
- **Gate:** none moved (mod hooks, the mod format and their docs are rewrite design; no rule of the original changes)
- **Owner:** Claude (project thread; the owner asked "what other things can be put into the api" and answered the list with "okay do all that", 2026-12-21; the six stages and their rules are the brief the project's assistant wrote from that list)
- **Prerequisites:** T1493 (host API 1.14 and the API Tour mod), T1492, T1064, T1076
- **Build/source identity:** a worktree of the main checkout's local `main` from `369a0211`, debug build of `KH2RW.exe`. Every game run validated the selected Steam source against `source-manifest-02.json` at its start (the room program refuses to run otherwise). Runs were unattended (`room … --autoplay`), with `KH2RW_MODS_DIR` and `KH2RW_SAVE_DIR` pointed at scratch folders outside the checkout, so the owner's mods, choices and saves were not touched.

The work is in stages, each merged and reported on its own. This record gains a section a stage.

## Stage 1 — host API 1.15: the game's own windows, prompts, enemy-side hits, save data, cutscenes

Commits `b96e678c`, `d63ebd1e`, `2913aa23` and the docs commit that carries this record. Twelve functions and six events.

| Group | Added |
| --- | --- |
| `control` | `talk_show`, `talk_choice`, `talk_close` (the game's talk window and its choice rows with the mod's text), `prompt_set`, `prompt_clear` (a point that offers the mod's label on Triangle) |
| `hud` | `info_show` (a line on the information bar, or among the "Obtained" lines) |
| `attack` | `enemy_attack_sphere` (a volume that strikes Sora and the party as an enemy's attack) |
| `cache` | `save_data_size`, `save_data_read`, `save_data_write` (64 KiB of the mod's own, kept with the save) |
| `session` | `cutscene_play` (one of the game's event scenes, by room and event name), `cutscene_play_made` (one of the mod's made scenes) |
| events | 26 a talk window of the mod's closed (with the row decided), 27 its line left the information bar, 28 its prompt was taken, 29 a save was loaded, 30 a new game began, 31 a cutscene began, ended or was refused (with which) |

How each is carried out:

- **Talk window.** The mods' window is one more `TalkWindow` beside the room's own (`test_room/mod_ui.rs`, stepped from `field_npcs::talk_tick` with the window's own presses and drawn with the talk windows in `room_hud`): the room's sheet, font and palette, the game's message codes (line 0x02, page 0x10, choice row 0x15 with the row's number as its signal). It sets `game.talking`, so the field is held as in a talk and `field_state` bit 4 and event 15 follow without more code.
- **Information lines.** Kind 0 goes through `info_bar.show`, as the game's own lines; kind 1 is pushed on the prize window's queue (`treasure_texts`) with the game's `09 icon` prefix.
- **Prompts.** Each is a reaction shape with the Talk row (0x1f) and an owner key in a range of the mods' own; the game's search, scoring, marker and press are untouched. A press of a mod's prompt tells its mod and does not run the Talk command.
- **Enemy-side volumes.** They join the path the room's kept Shadow uses for its claws (`room_enemy::combat_tick`): the same guard clash, hit test on Sora's HIT spheres, damage, reaction, spark and sounds, with a `ClawOwner` standing in for the attacker; the party members receive them through `party_room`'s claw samples. Default row: the first attack row of that enemy's clips; default strength: its own.
- **Save data.** A process-wide store (`code_mods::save_data`), written to `mod-data.json` beside the slot files when the save screen writes a slot and read back when the load menu loads one (`save_files::FileBackend`). The slot files' format is not touched.
- **Cutscenes.** The room hands over to the event player as a story event does (`host::Request::Event` with the room to come back to and the party's save carried), after checking the room's script archive has that event (`area::loading::event_names`) or the mod has that made scene.

## What the game runs showed (stage 1)

Five unattended runs of the API Tour mod in Twilight Town's Tram Common (`area-tt06-s` with the area's enemies, `area-tt06-quiet` without).

| Run | Seen |
| --- | --- |
| with enemies, `KH2RW_RC_PRESS=*` | 65 lines pass, none fail. `save_data`: 5 bytes written, read back, one past the limit refused. `info_show`: line 1 shown, event 27 when it had scrolled away; an "Obtained" line queued. `talk_choice`: window 1 up with two rows, a second window refused (`-3`), row 0 decided (event 26); `talk_show`: window 2 up; `talk_close`: it closed with "dropped". `enemy_attack_sphere`: Sora struck for 1 with the default row (`sora_hit`, ATKP 9, a hurt reaction) and the kind-7 event named a mod as the attacker. `prompt_set` / `prompt_clear`: set, replaced, cleared |
| without enemies, `KH2RW_RC_PRESS=*` | the prompt offered as command 31 with the game's marker and taken: event 28 with its key. `enemy_attack_sphere` answers `-2` (that test config starts no battle part) |
| `KH2RW_CHAIN=1` | `cutscene_play` of an event the room has not got and `cutscene_play_made` of a scene the mod has not got: both refused by event 31, and the log lists the room's fifteen events |
| `KH2RW_CHAIN=1`, the tour's Cutscene option 206 | event 206 of the room starts on the event player (seven actors), event 31 "began" with the ask's number and the scene's name |
| the same with `KH2RW_EVENT_SKIP_AT=120` | the scene is skipped two seconds in, the room starts again, event 31 "ended" with the same ask and scene |

Not seen in any run: events 29 and 30 in the game (the load menu and the title's New Game were not driven; the store itself has a test), a made scene played by `cutscene_play_made` (only its refusal), a party member struck by a mod's volume (the code path is the Shadow's, not run with members near), a guard against a mod's volume, a mod's talk window with more than one page, two mods asking for windows at once, and anything by hand.

## Checks (stage 1)

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- sdk_matches_host_api the_asks_of_1_15` | PASS (2) |
| `cargo test -p main --locked -- a_save_keeps_each_mods_own_data` | PASS (1) |
| `cargo build -p main --locked`; `cargo fmt --all` leaves only a file this change does not touch (`summon.rs`) | PASS |
| `cargo clippy -p code_mods -p main --all-targets --locked --no-deps -- -D warnings` | stops on the same four lints in code this change did not write (`boss.rs:59`, `party_bodies.rs:257`, `reaction_command.rs:570`, `world_map/made.rs:222`), as T1493 found; nothing in the new code |
| `cargo clippy --all-targets --locked -- -D warnings` (whole workspace) | stops earlier, on two lints in `data/src/worlds.rs`, which this change does not touch |
| The kit: `pack.ps1 examples/api-tour` | PASS |
| The game runs in the table above | PASS for what the table lists |
| Events 29 and 30 in the game, a made scene played, members struck, a guard, several mods at once, anything by hand | NOT RUN |
| The full test suite | NOT RUN (the project's rule: targeted tests only) |

## Stage 2 — host API 1.16: Sora's commands, hits, movement, field speed, menu rows

Seventeen functions and one event.

| Group | Added |
| --- | --- |
| `control` | `player_attack`, `player_cast`, `player_use_item`, `drive_change`, `deck_command_count`, `deck_command_get`, `deck_command`, `reaction_take` (Sora's own commands, asked for a tick); `player_tune` (speed, jump height, fastest fall), `ability_grant` (an ability held without a slot), `field_speed` (slow motion and a stop); `deck_rows`, `deck_attack` (a mod's rows in the Magic and Items lists, its label on the Attack row) |
| `attack` | `damage_scale` (what Sora, the party or the enemies take), `player_invulnerable`, `enemy_invulnerable` |
| `save` | `equip` (Keyblade, armor, accessory, as the camp's Equip moves them) |
| events | 32 one of the mod's rows was decided (the list and the row) |

How each is carried out (`test_room/mod_acts.rs` holds the game's side; the host's is `code_mods/src/api/v1_16.rs`):

- **Commands.** Each mod's asks for the tick are merged after the mods' tick and consumed in the field step where the player's own press is: a cast and an item join the pair the command menu hands the field (`commands`, right after the tour's own casts), Drive goes through the Drive part's `request`, a summon, a party limit and Dismiss through the requests the second deck's rows set, a reaction through the queued press. The game's own gates then apply untouched. `player_attack` starts a record with `Player::attack_record` (new; the record index `Action::Attack` carries) under `can_command`.
- **The second deck's list.** Built each tick from the same sources the deck's rows use (summon charms and the summon part's state, the party limits the limit part lists) and put in the snapshot; `deck_command` is refused in the host when the entry is not listed or is dimmed.
- **Equip.** One more save change (`SaveOp::Equip`), validated in the host against the snapshot (slot, item kind, stock) and applied with the camp's own state in `mod_hooks::equip`: stock moved in the room's and the camp's copies, the record's equipment, the weapon ability and the Keyblade in hand, then the abilities rebuilt.
- **Damage rates.** Three process-wide percents (`player::mod_rules`), applied as the last step at the sites that work a hit's damage out: Sora's (`enemy_battle_hits`, `room_enemy`, `shared_enemies`), the members' (`party_room/hits`), the enemies' (`enemy::damage`, and the arena's Shadow and Dusk). The arena's Soldier is not wrapped.
- **Hits kept off.** Sora: his vitals' invulnerable count is raised to the time asked. An enemy: its id is kept in a list the enemy runtime reads before an attack volume is tested on it.
- **Movement.** `player_tune` scales the walk and run speeds and the fall limit the field hands Sora's step each tick, and a new `Player.jump_scale` multiplies his jump height (High Jump's row too). Nothing is written to his record. Gravity is not changed: it is one constant inside closed-form arcs shared with every other fighter.
- **Abilities.** `ability_grant`'s list is added where the game builds Sora's abilities (`drive_room::rebuild_abilities`, after the free ability), by the same `add` the slots go through, so growth levels count; a change of the list rebuilds them.
- **Field speed.** The smallest factor any mod holds multiplies the field's speed carry in `boss::mission_tick` (where a mission's slow motion already is), so the field takes fewer of the game's ticks; the countdown runs in real ticks. `FieldMenus::up` no longer takes a step skipped by a mod's slow motion for a menu.
- **Menu rows.** The rows are chained after the game's own where the Magic and Items lists are built, and the Attack row's label replaced, in `room_simulate::command_menu`; a decided row of a mod's is caught before the game's own handling and told to that mod alone.

## What the game runs showed (stage 2)

Unattended runs of the API Tour mod in Twilight Town's Tram Common with the area's enemies: `--autoplay`, and `--command-deck-tour` with scripted presses for the lists.

| Function | Seen |
| --- | --- |
| `damage_scale` | at 0 % for Sora, the tour's enemy-side volume struck him and took 0 HP |
| `player_invulnerable` | 120 ticks asked: no hit of the tour's volume in those two seconds, struck again after |
| `enemy_invulnerable` | a practice dummy the tour brought: 0 hits of the tour's volume in its two seconds, 1 after |
| `player_tune` | return codes only (150 % taken, 9 % and 501 % refused); the change of his movement was not measured |
| `ability_grant` | High Jump LV1 held: the log's ability build shows its growth level while held and none after |
| `equip` | an accessory added to the stock, worn (stock 1 to 0), taken off, the stock put back |
| `field_speed` | 50 % for a second and a stop of 40 ticks: the log has both speeds and the return to 1; Sora's place did not change over 33 ticks of the stop |
| `player_cast` | Fire cast 14 ticks after the first ask (event 19) |
| `player_use_item` | a Potion from his slots used (event 20) |
| `player_attack` | the record he last swung starts 1 tick after the ask |
| `reaction_take` | the tour's own prompt taken (command 31, event 28) |
| `drive_change` | with three bars lent to the gauge: Valor Form 29 ticks after the ask, then the revert (event 16 twice) |
| `deck_command_count`, `deck_command_get`, `deck_command` | the list is empty in that room (no charm, no limit allowed) and an unlisted command is refused; no summon or limit was started |
| `deck_attack`, `deck_rows`, event 32 | the Attack row carries the tour's label and its press gives event 32; with scripted menu presses the tour's row at the end of the Magic list and of the Items list was decided, event 32 with the list each time |

Not seen in any run: a summon or a party limit started by `deck_command`, a Keyblade or armor changed by `equip`, the party's and the enemies' damage rates, `player_cast` of Cure on a member, a jump or a fall under `player_tune`, two mods asking at once, a mission's slow motion together with a mod's, anything by hand.

## Checks (stage 2)

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- sdk_matches_host_api the_asks_of_1_16` | PASS (2) |
| `cargo build -p main --locked`; `cargo fmt --all --check` names only `summon.rs`, which this change does not touch | PASS |
| `cargo clippy -p code_mods -p main --all-targets --locked --no-deps -- -D warnings` | stops on the same four lints as stage 1, none in the new code |
| The kit: `cargo clippy --all-targets --locked -- -D warnings` in `modding/`, `pack.ps1 examples/api-tour` | PASS |
| The game runs in the table above (the last `--autoplay` run: 80 lines pass, none fail, 21 seen, 7 waiting on events no unattended run reaches) | PASS for what the table lists |
| What the "Not seen" paragraph lists | NOT RUN |
| The full test suite | NOT RUN (the project's rule) |

## Evidence

Run logs and the scratch mods are outside the checkout, in the session's scratch folder (not kept). The tour's lines can be made again with the recipe in `docs/modding/testing.md` ("The API tour").

## Uncertainty

- A room started from a test config with no `enemy` section has no battle part, so `enemy_attack_sphere` answers `-2` there. The landing configs the game writes keep that section; whether every way of reaching a room does was not checked.
- The mods' save data lives in the game's process between rooms. Every part runs in one process today; a part started as a separate program would not carry it.
- A prompt follows the Talk row's rules, so in a room's first seconds and while Sora cannot act it is not offered; how that feels with a mod's prompt placed in a busy battle room was not looked at by a person.
- Stage 2: on a PC busy with other programs the tour was turned off twice for running past a tick's time during its first seconds (it does many checks in one tick); it now asks for 50 ms a tick in its `mod.json`. Not a fault of the new functions, but it shows a mod's time limit is tight under load.
- Stage 2: `player_attack` starts the swing without counting the combo on, as the game's scripts start one; how a chain of asks reads next to the player's own combo was not looked at.
- Stage 2: a mod's ask and the player's own press on one tick: the player's cast or item wins by the order of the code; not exercised.
- Stage 2: `damage_scale` is applied at each site that works damage out. A site missed would not be scaled; the ones found are listed above, and the arena's Soldier is knowingly left.
- The default row of `enemy_attack_sphere` is read from the kept enemy's clips (its smallest attack row), not from a table of the original's that says "default".

## Verdict

Stage 1: **PASS** at the level of the checks above (functions answer, the game carries each out in an unattended run); not looked at by a person.

Stage 2: **PASS** at the same level. Left out and said so in the reference's "Not in v1": one hit changed or cancelled as it lands (rates and times set ahead instead), gravity, a forced command, Limit Form's own limits, rows with a cost or a dimmed state.

## Next

Stage 3: missions, the world map's worlds, shops, synthesis, the Journal, puzzle pieces, chests, levels, and the events of progress.

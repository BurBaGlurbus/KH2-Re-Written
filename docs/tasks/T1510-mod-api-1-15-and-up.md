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

## Stage 3 — host API 1.17: missions, shops, the world map's worlds, the Journal's flags, chests, puzzle pieces, the workshop, EXP and levels, and the events of progress

Twenty-four functions and twelve events.

| Group | Added |
| --- | --- |
| `world` | `mission_state`, `mission_name` (the room's mission: state, timer, counts, combo, stopwatch, end code, file name); `shop_count`, `shop_signal`, `shop_goods` (the game's shops and what each would sell now); `chest_bit` (a room chest's bit in the save) |
| `session` | `mission_start` (one of the game's missions by its file's name, in a room that has none), `mission_stop` (the mod's own) |
| `control` | `shop_open` (a shop's screen over the field) |
| `save` | `shop_stock` (an item added to or taken from a shop while the mod is on); `world_state`, `world_state_set`; `menu_flag`, `menu_flag_set`; `chest_opened`, `chest_opened_set`; `puzzle_piece`, `puzzle_piece_set`; `synthesis_state`, `synthesis_stock`, `synthesis_stock_set`; `player_exp_add`; `form_level_set`, `summon_level_set` |
| events | 33 an enemy appeared, 34 a prize orb taken, 35 EXP gained, 36 munny changed, 37 a party member down or up, 38 game over began or Continue chosen, 39 the room about to be left, 40 a summon called or gone, 41 a party limit begun or ended, 42 an ability learned, 43 an item obtained (chest, prize box, story gift, shop), 44 a mission started, cleared, failed or not found |

How each is carried out (`test_room/mod_progress.rs` holds the game's side; the host's is `code_mods/src/api/v1_17.rs`):

- **Mission read.** A view built each tick from the room's mission and the mission script's shared readouts (timer, three counts, combo, stopwatch), with the mod that started it when one did.
- **Mission start.** The ask is taken in `boss::mission_tick`, where the room's own mission starts, and goes through the same load and the same start block; it is refused while a mission is in the room and dropped while the room's own is still to come. A name the game has no file for is told to the asking mod (event 44, 3). `mission_stop` drops only the asking mod's mission, as a room change drops a room's.
- **Shops.** The goods come from the shop table by the same routine the shop screen uses (the story's flags and the town rule counted), then every mod's changes in the mods' order; the shop screen applies the same changes when it opens. `shop_open` sets the request a shopkeeper's talk sets.
- **Worlds, flags, chests, pieces, the workshop.** Eight more save changes, each validated in the host against the snapshot and applied to the same state the game's own code reads: the world record's state, the menu flag words, the chest bits (the save block and the Journal's copy), the camp's puzzle pieces, the workshop's store in the save block.
- **EXP and levels.** `player_exp_add` calls the routine an enemy's EXP goes through, so levels come with their stats, abilities and panel. `form_level_set` and `summon_level_set` give the EXP a level takes through the Drive form's and the summons' own EXP steps, level by level; they never lower a level and stop at the game's caps.
- **Events.** Item, prize and game over events are noted where the game does the thing (chest, prize pickup, story gift, shop, game over start, Continue); enemy appearances come from the enemy list the mods are already given; munny, EXP, party members down, a door, a summon, a limit, an ability and the mission are worked out by comparing a tick with the last. A loaded save's numbers are where those start from, not a change.

## What the game runs showed (stage 3)

Unattended `--autoplay` runs of the API Tour mod.

| Function or event | Seen |
| --- | --- |
| `world_state`, `world_state_set` | Twilight Town's record read (2), set to 1, read back two ticks later, put back |
| `menu_flag`, `menu_flag_set`; `chest_opened`, `chest_opened_set`; `puzzle_piece`, `puzzle_piece_set` | one of each turned over, read back, put back |
| `chest_bit` | the list matches the room's chests (the rooms run had none) |
| `synthesis_state`, `synthesis_stock`, `synthesis_stock_set` | the workshop's numbers read; a material's held count raised by three, read back, put back; a non-material and 1000 refused |
| `shop_count`, `shop_signal`, `shop_goods`, `shop_stock` | 21 shops; the first shop's two goods; an item added shows last in its goods, taken out it is gone |
| `shop_open` | with the tour's Shop option: the shop screen opened for that shop (the log's shop event); a number that is no shop refused |
| `mission_state`, `mission_name` | in a room with its own mission (a Hollow Bastion room): running, its name, event 44 "started" with the mission's number; in a room with none: no mission |
| `mission_start`, `mission_stop`, event 44 | a name the game has not got: told "not found"; with the tour's Mission option a Twilight Town mission started in another Twilight Town room, was read as running (one count) and dropped three seconds later. Its script faulted every tick there, as a mission outside its own room does |
| `player_exp_add` | one EXP: the total rose by one (event 35) |
| `form_level_set`, `summon_level_set` | the level a form has is taken, level 8 and level 0 refused; with the tour's Levels option Valor Form and the summons each rose from 1 to 2 (the log has the form's level-up with its ability) |
| events 33, 34, 35, 36, 42 | enemies as the room starts and as waves come, orbs taken by Sora and by members, EXP from kills, munny from orbs and from the tour's own change, an ability the tour put in a slot |

Not seen in any run: events 37 to 41 and 43 (a member falling, a game over and its Continue, a door, a summon, a party limit, an item from a chest, a prize box, a gift or a shop); a mission started by a mod in the room it was written for, and one cleared or failed while a mod reads it; a purchase in a shop a mod opened or stocked; the world map after `world_state_set`; the Journal after a flag, chest or piece change; a save made after any of the changes and loaded again; two mods at once; anything by hand.

## Checks (stage 3)

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- sdk_matches_host_api the_asks_of_1_17` | PASS (2) |
| `cargo build -p main --locked`; `cargo fmt --all --check` names only `summon.rs`, which this change does not touch | PASS |
| `cargo clippy -p code_mods -p main --all-targets --locked --no-deps -- -D warnings` | stops on the same four lints as stages 1 and 2, none in the new code |
| The kit: `cargo clippy --all-targets --locked -- -D warnings` in `modding/`, `pack.ps1 examples/api-tour` | PASS |
| The game runs in the table above (the battle-room run: 103 lines pass, none fail, 28 seen, 13 waiting on events no unattended run reaches) | PASS for what the table lists |
| What the "Not seen" paragraph lists | NOT RUN |
| The full test suite | NOT RUN (the project's rule) |

## Stage 4 — host API 1.18: the room's enemies directed, a mod's own solid shapes, exits, fog, tint and light, people and chests hidden

Nineteen functions, one event and one new permission group.

| Group | Added |
| --- | --- |
| `enemies` | `enemy_act_count`, `enemy_act_name` (the names of an enemy's script acts, in the order `enemy_state` numbers them) |
| `spawn` | `enemy_act` (start one of its acts), `enemy_motion` (play one of its motions), `enemy_freeze` (hold it still for up to ten seconds), `enemy_target` (turn it on a party member, or give it back) |
| `world` | `exit_count`, `exit_state` (the room's exits: where each leads, whether it is open, its zone); `room_fog_get`; `room_light_get` |
| `room` (new) | `solid_box`, `solid_clear`; `exit_block`; `room_fog_set`, `room_fog_reset`; `room_tint`; `room_light_set`; `npc_hide`, `chest_hide` |
| events | 45 Sora stands at an exit a mod keeps shut |

How each is carried out (`test_room/mod_room.rs` holds the game's side; the host's is `code_mods/src/api/v1_18.rs`):

- **Acts and motions.** The enemy's script already keeps a table of its acts by name; the names are given to the mods once the script has made the table. `enemy_act` goes through the step the script itself uses to change act, `enemy_motion` through the step that starts a motion by slot. Both ride the list of enemy changes that `enemy_set_hp` uses, applied after the mods' tick.
- **Freeze.** A count of ticks kept per mod and enemy; while any runs the enemy's tick is paused where the game pauses enemies for a summon's entrance. The test arena's own Shadow is held the same way.
- **Target.** Where the enemy's script is handed Sora's place, it is handed the chosen member's while that member stands in the field and is not down.
- **Solid boxes.** A one-node collision mesh built from the box's half sizes (synthetic, eight corners and six faces) is added to the room's collision world through the path the game's own moving platforms and doors use, under an owner key of the mod's, and placed by a matrix each tick; riders are carried as on a platform.
- **Exits.** Read from the room's setup points that lead to another room, with the zone the point has (or the one its record would make while the point is off). A shut exit is refused where the game refuses the story's own closed destinations; event 45 is told once a second while Sora stands in it.
- **Fog, tint, light.** The room's fog parameters and the sixteen-row light table are overridden on the drawn room and the room's own are remembered and given back; the tint is folded into the scene tint the game already has for a boss's dimming.
- **Hidden people and chests.** A flag on the room's person or chest: not drawn, no talk or open prompt, no push shape. Nothing of the story or the save is touched.
- **Leaving the room** clears every hold of this stage, as it clears prompts.

Left out, and said so in the reference's "Not in v1": placing, moving or removing a person or a chest as an object of the game's (the room's script, the story's flags and the save's chest bits each hold a part, and no one call keeps them in step; the cookbook shows a mod's own made from a model, a prompt and its save data); shapes other than boxes and a mod's boxes inside `raycast` / `floor_y` / `collision_triangles`; acts and motions for enemies with no script; lights of a mod's own, the map's baked colours, fog in a room that has none; opening an exit the story keeps shut.

## What the game runs showed (stage 4)

Unattended `--autoplay` runs of the API Tour mod in four rooms.

| Function or event | Seen |
| --- | --- |
| `exit_count`, `exit_state` | a Twilight Town room lists 15 exits; a Pride Lands room's too; a room with no exit that has a zone says so |
| `exit_block`, event 45 | the first exit with a zone shut; Sora stood in its zone for seven ticks and stayed in the room; event 45 came; opened again. Seen in two rooms |
| `room_fog_get`, `room_fog_set`, `room_fog_reset` | the room's fog read, set red for three seconds and given back (the log has both; captures show the change); a room with no fog reads none and refuses a set; the game's "no fog" setting is refused |
| `room_tint`, `room_light_get`, `room_light_set` | a cold tint and one red light row for three seconds, then given back; the captures show the scene cold and then as before |
| `npc_hide`, `chest_hide` | the first person and the first chest hidden and shown again (a room with five chests for the chest); the person reads hidden; past the last is refused |
| `solid_box`, `solid_clear` | a box three metres over Sora: Sora, stood above it, lands and stays on its top (the log has him riding the mod's shape), and falls to the floor once it is cleared. Seen in four rooms |
| `enemy_act_count`, `enemy_act_name` | a Soldier the tour brought has 26 named acts |
| `enemy_freeze` | held for a second: it moved 0 and its motion clock did not advance over 46 ticks; flag 4 read |
| `enemy_target` | the first member taken; a fourth refused |
| `enemy_act`, `enemy_motion` | its "idle" act started and read back as the running act; motion slot 0 asked and then read as the motion it plays |

Not seen in any run: a hidden person or chest looked at on the screen (the flags and the refusals were read); an enemy turned on a party member actually going for that member (the ask was taken and held); a hand-made enemy's refusal in the game (the host test has it); a box moved with a rider on it; an enemy or a party member against a box; the camera against a box; an attack act started in reach of its target; two mods at once; anything by hand.

One finding along the way: a frozen enemy can still be struck, and a blow changes its act once it is let go. The reference says so and the tour holds its enemy from harm while it is frozen.

## Checks (stage 4)

| Check | Result |
| --- | --- |
| `cargo test -p code_mods --locked -- sdk_matches_host_api the_asks_of_1_18` | PASS (2) |
| `cargo build -p main --locked`; `cargo fmt --all --check` names only `summon.rs`, which this change does not touch | PASS |
| `cargo clippy -p code_mods -p main --all-targets --locked --no-deps -- -D warnings` | stops on the same four lints as stages 1 to 3, none in the new code |
| The kit: `cargo clippy --all-targets --locked -- -D warnings` in `modding/`, `pack.ps1 examples/api-tour` | PASS |
| The game runs in the table above (the battle-room run: 118 lines pass, none fail, 33 seen, 13 waiting on events no unattended run reaches) | PASS for what the table lists |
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
- Stage 3: a mission started outside its own room runs its script against a room that has none of its objects; the one tried faulted every tick and logged each fault. Whether any mission does harm that way (a script that warps Sora, or holds the game over off) was not surveyed; `mission_stop` and a room change drop it.
- Stage 3: the events worked out by comparison cannot tell who made a change, so a mod hears its own `munny_set` and the debug menu's edits as events 36, 35 and 42. The autoplay harness sets a starting EXP in its first tick, which shows as one event 35.
- Stage 3: `world_state_set` writes the world record's state alone. The world map reads it when it is next built; what a world opened ahead of the story looks like inside was not looked at.
- Stage 3: `form_level_set` and `summon_level_set` were seen for one level each; a jump of several levels runs the same step in a loop and was not run.
- The default row of `enemy_attack_sphere` is read from the kept enemy's clips (its smallest attack row), not from a table of the original's that says "default".
- Stage 4: `enemy_target` hands the script a member's place where it would have Sora's. Scripts that find Sora another way (a search of their own, a reaction command's partner) are not turned; which enemies those are was not surveyed.
- Stage 4: an act started by a mod runs under the script's own rules from its first tick. Acts named for a death, a leave or an event do what the script wrote for them; a mod that starts one out of place can end a fight or leave an enemy standing. The reference says the names are the script's.
- Stage 4: a mod's box is checked like a moving platform. Sora set down on one was seen; pressed between a moving box and a wall was not, and the game's own squeeze handling is all there is.
- Stage 4: an exit read while its point is off gets the zone its record would make; whether every room's records give the zone the game would give was checked in two rooms only.
- Stage 4: the fog override writes the drawn room's materials that carry fog. A room that swaps its drawn layers during a visit (an event's set) would bring layers with the room's own fog until the next tick's write; not looked for.

## Verdict

Stage 1: **PASS** at the level of the checks above (functions answer, the game carries each out in an unattended run); not looked at by a person.

Stage 2: **PASS** at the same level. Left out and said so in the reference's "Not in v1": one hit changed or cancelled as it lands (rates and times set ahead instead), gravity, a forced command, Limit Form's own limits, rows with a cost or a dimmed state.

Stage 3: **PASS** at the same level. Left out and said so in the reference: a party member's level (the field does not read it yet), lowering a form's or the summons' level, the workshop's EXP, level and recipe list as changes, Journal entries of a mod's own (the pages are worked out from the flags a mod can now set), a mission of a mod's own writing, setting a mission's counts or timer, ending the room's own mission.

Stage 4: **PASS** at the same level. Left out and said so in the reference: placing, moving or removing the game's people and chests (hidden instead, and a recipe for a mod's own), collision shapes other than boxes, acts for enemies with no script, lights of a mod's own and fog in a room that has none.

## Next

Stage 5: the game's effect files by name and a mod's own, video, text in several languages, screen fades and camera shake, more of sound and of the HUD.

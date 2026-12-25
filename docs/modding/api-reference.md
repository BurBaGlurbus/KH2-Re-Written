<h1 align="center">Host API v1 reference</h1>

<p align="center">
  <b>Every function a code mod can call, its arguments, units and limits.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <b>API reference</b> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [Conventions](#conventions)
- [What the mod exports](#what-the-mod-exports)
- [Return values](#return-values)
- [Permission groups](#permission-groups)
- [Core (no permission)](#core-no-permission)
- [Input (`input`)](#input-input)
- [Player (`player`)](#player-player)
- [Control (`control`)](#control-control)
- [Camera (`camera`)](#camera-camera)
- [HUD (`hud`)](#hud-hud)
- [Sound (`sound`)](#sound-sound)
- [World (`world`)](#world-world)
- [Enemies (`enemies`)](#enemies-enemies)
- [The mod's own files (`assets/`, no permission) — 1.13](#the-mods-own-files-assets-no-permission--113)
- [Needs (`needs`)](#needs-needs)
- [Cache (`cache`)](#cache-cache)
- [Attack (`attack`) — 1.1](#attack-attack--11)
- [Models (`models`) — 1.1](#models-models--11)
- [Settings (`settings`) — 1.1](#settings-settings--11)
- [Spawn (`spawn`) — 1.3](#spawn-spawn--13)
- [Party (`party`) — 1.4](#party-party--14)
- [Net (`net`) — 1.6](#net-net--16)
- [Session (`session`) — 1.6](#session-session--16)
- [Players (`players`) — 1.7](#players-players--17)
- [Save (`save`) — 1.3](#save-save--13)
- [Room (`room`) — 1.18](#room-room--118)
- [Several mods at once](#several-mods-at-once)
- [Limits](#limits)
- [Not in v1](#not-in-v1)

</details>

Every function a code mod can call, as the game offers it in WebAssembly module `kh2`,
with the Rust SDK (`kh2mod`) wrapper beside it. The game's side is
`source/code_mods/src/api.rs`; the SDK's raw declarations are `modding/sdk/src/sys.rs`.

## Conventions

| Thing | Convention |
| --- | --- |
| Pointers | `i32` offsets into the mod's exported `memory`. A pointer and length outside it is a bug: the call **traps** and the mod is turned off for the session. |
| Text | UTF-8, passed as pointer + length. Text out: the function writes up to `cap` bytes and returns the full length. Text in that is longer than `log`, `hud_text`, `bind`, `world_find` or a `needs` or `cache` name takes is cut at a whole character; the other functions refuse a text that is too long (`-1`; `deck_party` `-3`). Text that is not UTF-8: see [Return values](#return-values). |
| Return codes | `0` or a count/id on success. Negative: `-1` bad argument, `-2` not available now, `-3` past a limit, `-4` not there, `-5` input/output failed. Which reads give 1 and which 0: [Return values](#return-values). |
| Booleans | `i32` 0 or 1. |
| Positions | Field units, **Y up**. Sora is about 171 units tall (roughly 1 unit = 1 cm). |
| Facing (yaw) | Radians about +Y. Yaw 0 faces +Z; forward is `(sin yaw, 0, cos yaw)`. |
| Matrices | 16 `f32`, column-major (glam / Bevy layout): elements 12, 13, 14 are the translation. |
| HUD canvas | 1280 × 720 for the 16:9 picture, (0, 0) top-left, y down. A wider window widens it around x 640 (`hud_canvas`). |
| Colours | `u32` `0xRRGGBBAA`, straight alpha, gamma space (as authored). |
| Time | Ticks, 60 a second. The player's real time is `clock_now` (1.20): it differs from one player to the next, so nothing of a shared game is decided by it. |
| Sound | 48,000 Hz out. Streams are stereo interleaved `f32` −1..1. |
| Sticky requests | Hold until the mod changes them (or stops): control lock (`control_lock`), blocked buttons (`control_block`), hidden HUD parts (`hud_hide`, `hud_hide_game`), the hidden Keyblade (`player_hide_weapon`), the held mouse (`mouse_capture`), the camera override, Sora's bone pose (`player_set_pose`), the managed party (`party_manage`), the mod's command in the Party row (`deck_party`), and from 1.15 its Triangle prompts (`prompt_set`, until the room changes), and from 1.16 its damage rates (`damage_scale`), Sora's tuned movement (`player_tune`), the abilities it holds on him (`ability_grant`) and its rows in the command menu (`deck_rows`, `deck_attack`), and from 1.17 its changes to what the shops sell (`shop_stock`), and from 1.18, until the room changes, the party member an enemy is turned on (`enemy_target`) and everything of the `room` group (`solid_box`, `exit_block`, `room_fog_set`, `room_tint`, `room_light_set`, `npc_hide`, `chest_hide`)., and from 1.19 the other screens its HUD and sound go to (`hud_screens`), whether its models cast shadows (`model_shadows`), its marks on the navigation map (`map_marker`, until the room changes) and its streamed music (`music_stream`, until it ends or is stopped), and from 1.20 its entry in the camp menu (`camp_entry`), and from 1.22 the keyboard its text box takes (`text_capture`). Held for all mods together until changed: another player's Sora, ship and pose (`other_show`, `other_ship`, `other_pose`), whether the game draws his body (`other_body`, 1.20), another game's enemies (`enemies_show`), this game's seat (`players_seat`), whether a fallen Sora waits for the others (`players_fall_waits`, 1.21), the duel and its speed (`duel_set`, `duel_speed`), the debug menu's lock (`debug_menu_allow`). See [Several mods at once](#several-mods-at-once). |
| One-tick requests | Applied once, this tick: position, facing, HP, MP, attack volumes, shown models and meshes (`model_show`, `model_play`, `model_pose`, `mesh_show`), spawns, `save` and `party` changes, `title_release`, and from 1.13 changes to enemies (`enemy_set_hp`, `enemy_move`, `enemy_remove`), `effect_play`, `pad_rumble` and `settings_set`; from 1.15 the enemies' side's volumes (`enemy_attack_sphere`); from 1.16 Sora's commands (`player_attack`, `player_cast`, `player_use_item`, `drive_change`, `deck_command`, `reaction_take`) and `equip`. Asked once and running for their own number of ticks (1.16): `field_speed`, `player_invulnerable`, `enemy_invulnerable`. From 1.17: `mission_start`, `mission_stop`, `shop_open` and the `save` group's new changes (`world_state_set`, `menu_flag_set`, `chest_opened_set`, `puzzle_piece_set`, `synthesis_stock_set`, `player_exp_add`, `form_level_set`, `summon_level_set`). From 1.18: `enemy_act`, `enemy_motion`, and, asked once and running for its own number of ticks, `enemy_freeze`. From 1.19: `camera_shake`, the changes to a running effect (`effect_move`, `effect_face`, `effect_scale`, `effect_colour`, `effect_stop`), and, asked once and running on their own, the screen's cover (`screen_fade`, `screen_flash`), an effect (`effect_start`, `effect_start_on`) and a video (`video_open`, `video_open_game`). The clip stack and the layer (`hud_clip_push`, `hud_layer`) start again each tick. From 1.20: `camp_page_close`. |
| HUD list | Replaced by each tick's draws: draw every tick. |

## What the mod exports

| Export | Signature | When |
| --- | --- | --- |
| `memory` | memory | Required (Rust makes it). |
| `kh2_tick` | `() -> ()` | Required. Every field tick, within `limits.tick_ms`; for a mod whose `mod.json` says `"api": "1.3"` or later, 60 times a second on every screen (see `screen`). |
| `kh2_init` | `() -> i32` | Optional. Once, before the first tick, on a worker thread, within `limits.init_s`. Return 0 to run; anything else keeps the mod off. |
| `kh2_stop` | `() -> ()` | Optional. When the game closes normally, and when the mods are read again while it runs (Shift+R: the running copy is stopped, then every enabled mod starts afresh in a new sandbox, its `kh2_init` again); within 100 ms, and it may get the one 250 ms extension a late tick gets ([Limits](#limits)) when its last tick did not use it, so 350 ms at the very most. Past that it is cut off, and the game goes on closing or reloading. Not called for a mod turned off by a trap or an overrun. |
| `kh2_api` | `() -> i32` | Optional. The host API version the module was built for, `major << 16 \| minor` (1.0 is `0x10000`). Checked as `mod.json`'s `"api"` is, before `kh2_init`. |

The SDK's `export_mod!(Type)` makes all four from `impl Mod for Type`.

This page describes the host API the game in this folder offers: its number is `HOST_API`
in `source/code_mods/src/spec.rs`, and the SDK's is `kh2mod::API`. Functions added after
1.0 are marked with the version they came in; one with no mark has been there since 1.0.
Write the highest mark among the functions a mod uses as its `mod.json` `"api"`. Within a
major version no function is removed or changed: [compatibility.md](compatibility.md) has
the rules and what the game does with a mod made for another version.

While any mod is still compiling or in `kh2_init`, the title screen (and the field, if
the player starts first) shows a small "Preloading mods" panel with the mod's name from
`mod.json`; a mod whose start fails gets a short line there for a few seconds. The
screens under it stay usable.

During `kh2_init` (and off the field, `screen`) there is no field: player, camera, world and enemy functions
return nothing (`0`, `-2` or empty), the tick count is 0, and input reads as nothing held.
Binding, textures, sounds, needs, the cache and logging all work.

## Return values

The codes of the Conventions table hold everywhere, but success is not written one way.
Each function's own text is the contract; these are the rules behind them.

| What | Returns |
| --- | --- |
| A function that writes one fixed block and may have nothing to write | **1** when it wrote, 0 when there was nothing: `player_position`, `player_velocity`, `player_root`, `camera_get`, `mouse_delta`, `mouse_position`, `raycast`, `enemy_get`, `event_next`, `model_bounds`, `drive_gauge`, `party_member`, `other_at` (1 with a point on the screen, 0 shown but off it), and 1.13's `pad_state`, `enemy_state`, `lock_target`, `hud_text_size` and `settings_value` |
| The five reads that give **0** when they wrote | `other_gauge`, `ship_state`, `net_local_ip`, and from 1.21 `net_vpn_ip` and `area_programs` (negative when there is nothing) |
| A function that writes text or a list | the full length or count (it writes no more than `cap`) |
| A request | 0 when taken, or the new thing's id, handle or voice (above 0; a socket's handle and a binding's start at 0) |
| No field, no Sora | `-2` from the whole-number reads (`player_hp`, `player_bones`, `area_id`, `party_count`, `munny`, ...); 0 from the block reads above and from `player_yaw`, `camera_fov`, `collision_count`, `enemy_count` |
| Past the end of a list | not one code: `enemy_get` 0, `enemy_name`, `enemy_kind_name` and `sound_game_name` `-4`, `party_member` `-1` |
| A count over a cap | not one code: `model_pose` over 512 bones is `-1`; `player_set_pose` and `other_pose` over 1024 are `-3`; `deck_party` with a label or row too long is `-3` |

Text that is not UTF-8:

| Functions | What happens |
| --- | --- |
| `log`, `hud_text`, `bind`, `world_find`, `deck_party`, the `needs` and `cache` names | the call **traps**: the mod is turned off |
| `item_find` | read with each bad byte as the replacement character (it then finds nothing: `-4`) |
| `settings_get`, `settings_text`, `settings_set`, `settings_value` | `-1` |
| `hud_text_size` | the call **traps**, as `hud_text` does |
| the asset paths (`asset_size`, `asset_read`, `texture_asset`, `sound_asset`) | the call **traps** |
| model and motion names (`model_show`, `enemy_spawn`, `model_motion_ticks`, ...) | `-1` (they take letters, digits and `_` only) |
| `sound_game` | `-4` (no sound has that name) |

Within major version 1 none of these change: a function that should have answered
otherwise gets a new function under a new name.

## Permission groups

A module may import only module `kh2` (and wasm-bindgen's placeholder modules, whose
functions trap if called). A module that imports a function of a group not listed in `mod.json` `"permissions"`
is not run; the Mods screen names the function and the group. Core functions need no
permission. A mod with `"needs"` gets `needs` automatically; a mod with `"settings"` pages
must list `settings` itself.

Some functions are not in the group their name suggests. They cannot move within major
version 1, so list the group the function is in:

| Function | Its group | Not |
| --- | --- | --- |
| `title_release` | `input` (a title row needs `input`) | `session`, where `title_continue` is |
| `area_entrance` | `session` | `world`, where `area_id`, `area_name` and `world_find` are |
| `enemy_kind_count`, `enemy_kind_name`, `enemy_spawn`, `enemy_spawn_dummy` | `spawn` | `enemies`, where `enemy_count`, `enemy_get` and `enemy_name` are |
| `deck_party` | `control` | `hud` or `party` |
| `player_state` | `players` | `player` |
| `player_set_position`, `player_set_yaw`, `player_set_pose`, `player_set_hp`, `player_set_mp`, `player_hide_weapon` | `control` | `player`, which only reads |
| `duel_set` and the other `duel_` functions | `players` | (there is no `duel` group) |
| `drive_gauge`, `drive_gauge_set` | `save` | `player` |
| `item_name`, `item_find`, `item_kind`, `item_icon` (1.14), `screen` | core, no permission | `save` |
| `enemy_set_hp`, `enemy_move`, `enemy_remove` (1.13) | `spawn` (the group that changes the room's enemies) | `enemies`, which only reads (`enemy_state` and `lock_target` are there) |
| `player_stats`, `equipment`, `drive_gauge_fill` (1.13) | `save` | `player` |
| `effect_play` (1.13) | `models` | `players`, where `duel_effect` is |
| `text_typed`, `pad_state`, `pad_rumble` (1.13) | `input` | |
| `asset_count`, `asset_name`, `asset_size`, `asset_read` (1.13) | core, no permission (they are the mod's own bytes) | `needs` or `cache` |
| `magic_level`, `magic_level_set`, `form_state`, `summon_state` (1.14) | `save` | `player` |
| `npc_count`, `npc_state`, `npc_name`, `chest_count`, `chest_state`, `prize_count`, `prize_state` (1.14) | `world`, with the rest of what the room is made of | `enemies` or a group of their own |
| `prize_drop` (1.14) | `spawn` (it puts something in the room) | `world`, which only reads |
| `party_stats`, `party_set_hp`, `party_set_mp` (1.14) | `party` | `control`, where `player_set_hp` is |
| `touch_count`, `touch_state` (1.14) | `input` | |
| `players_version` (1.14) | `players` | core |
| `talk_show`, `talk_choice`, `talk_close`, `prompt_set`, `prompt_clear` (1.15) | `control` (a talk window holds the field as `control_lock` does, and a prompt takes Triangle) | `hud`, which only draws |
| `info_show` (1.15) | `hud` | |
| `enemy_attack_sphere` (1.15) | `attack`, where `attack_sphere` is | `enemies` or `spawn` |
| `save_data_size`, `save_data_read`, `save_data_write` (1.15) | `cache` (the mod's own bytes, kept for it) | `save`, which is the game's progress |
| `cutscene_play`, `cutscene_play_made` (1.15) | `session` (they take the game from the room, as `travel` does) | `world` |
| `player_attack`, `player_cast`, `player_use_item`, `drive_change`, `deck_command_count`, `deck_command_get`, `deck_command`, `reaction_take` (1.16) | `control` (they move Sora, as `control_lock` holds him) | `player`, which only reads |
| `player_tune`, `ability_grant`, `field_speed` (1.16) | `control` (how Sora and the field move, while the mod holds it; the save is not touched) | `save` |
| `deck_rows`, `deck_attack` (1.16) | `control`, where `deck_party` is | `hud` |
| `damage_scale`, `player_invulnerable`, `enemy_invulnerable` (1.16) | `attack` (what a hit does) | `enemies` or `spawn` |
| `equip` (1.16) | `save` (a later save keeps it) | `control` |
| `mission_state`, `mission_name`, `shop_count`, `shop_signal`, `shop_goods`, `chest_bit` (1.17) | `world` (reads of the room and the game's tables) | `save`, which changes things |
| `mission_start`, `mission_stop` (1.17) | `session` (they change what the room is for, as `cutscene_play` does) | `world`, `control` |
| `shop_open` (1.17) | `control`, where `talk_show` is (it puts a screen over the field) | `session` |
| `shop_stock`, `world_state`, `world_state_set`, `menu_flag`, `menu_flag_set`, `chest_opened`, `chest_opened_set`, `puzzle_piece`, `puzzle_piece_set`, `synthesis_state`, `synthesis_stock`, `synthesis_stock_set`, `player_exp_add`, `form_level_set`, `summon_level_set` (1.17) | `save` (the game's progress; a later save keeps all but `shop_stock`, which is in it because it changes what the player can buy) | `world`, `control` |
| `enemy_act_count`, `enemy_act_name` (1.18) | `enemies`, which reads | `spawn` |
| `enemy_act`, `enemy_motion`, `enemy_freeze`, `enemy_target` (1.18) | `spawn` (the group that changes the room's enemies, as `enemy_set_hp` does) | `enemies`, which only reads; `attack` |
| `exit_count`, `exit_state`, `room_fog_get`, `room_light_get` (1.18) | `world` (reads of the room) | `room`, which changes it |
| `solid_box`, `solid_clear`, `exit_block`, `room_fog_set`, `room_fog_reset`, `room_tint`, `room_light_set`, `npc_hide`, `chest_hide` (1.18) | `room`, a group of its own: what changes the room Sora is in for the visit | `world`, which only reads; `control`; `models` |
| `language` (1.19) | core, no permission (it is how the mod picks its own text) | `settings` |
| `volume_get`, `sound_playing`, `sound_voice_of`, `music_stream` (1.19) | `sound` | `settings` (the volumes are the player's, read only); `party` |
| `screen_fade`, `screen_flash`, `hud_clip_push`, `hud_clip_pop`, `hud_layer`, `hud_screens`, `hud_part_rect`, `map_marker`, `map_marker_clear` (1.19) | `hud` (all of it is drawn on the screen) | `camera`; `world` |
| `video_open`, `video_open_game`, `video_texture`, `video_state`, `video_close` (1.19) | `hud` (a video is a texture the mod draws; its sound comes with it) | `sound`; a group of its own |
| `camera_shake` (1.19) | `camera` | `control` |
| `model_shadows`, `model_asset_clip_count`, `model_asset_clip_ticks`, `model_asset_clip` (1.19) | `models` | |
| `effect_file`, `effect_asset`, `effect_file_state`, `effect_element`, `effect_start`, `effect_start_on`, `effect_move`, `effect_face`, `effect_scale`, `effect_colour`, `effect_stop`, `effect_alive` (1.19) | `models`, where `effect_play` is (an effect is drawn in the room and hits nothing) | `attack`; a group of its own |
| `action_state`, `action_sticks`, `binding_inputs` (1.20) | `input` | `control`, which changes what Sora does with a press |
| `clock_now` (1.20) | core, no permission | `session` |
| `camp_entry`, `camp_page_state`, `camp_page_close` (1.20) | `hud` (the page is drawn by the mod on the screen; reading the player on it is `input`) | `settings`, which is the game's own pages for a mod; `control` |
| `other_body` (1.20) | `players`, where `other_show` and `other_pose` are | `models`, which is what the mod then draws him with |
| `texture_load`, `texture_asset` (1.13) | `hud`, where `texture_create` is | |
| `sound_asset` (1.13) | `sound`, where `sound_load` is | |

Two pairs with names alike: `model_motion_length` takes a motion's **slot number**,
`model_motion_ticks` (1.12) its **name** as text (a slot in decimal or an event motion); both
give ticks. `hud_hide_game` and `hud_hide` set the same state.

Events (`event_next`) are not in a group: every running mod gets every event, whatever its
permissions. A mod with no `player` or `enemies` permission still hears each hit, with the
HP left and the enemy's id.

---

## Core (no permission)

### `api_version() -> i32`
The host API's major version: `1`. SDK: `kh2mod::api_version()`. (The game will not start
a mod that imports a function it lacks. The SDK's own version is `kh2mod::API`.)

### `api_minor() -> i32` — 1.13
The host API's minor version: 13 on the first game that has this function. A mod that
imports it does not start on an older game, so it tells games from 1.13 on apart, not older
ones; for those, `mod.json`'s `"api"` is what makes the game say "made for a newer game".
SDK: `kh2mod::api_minor()`.

### `game_version() -> i32` — 1.13
The game's own version as `major << 16 | minor << 8 | patch` (1.2.0 is `0x010200`). For a
log line or a bug report; decide what the mod may call from the host API version, not from
this. SDK: `kh2mod::game_version() -> (u8, u8, u8)`.

### `log(level: i32, ptr: i32, len: i32)`
Writes a line to the game's log as `[mod <name>] <level>: <text>`. Levels: 0 debug,
1 info, 2 warning, 3 error. At most 200 lines a second (the rest of that second are left
out, with one note) and 1000 characters a line (a longer one is cut). The second is 60
counts of `tick_count`, not wall time: all of `kh2_init` (tick 0) shares one budget of 200
lines with the first 60 ticks. A long start-up report belongs in fewer, longer lines.
SDK: `log::debug/info/warn/error(&str)`, `kh2mod::info!("..", ..)`. Panics are logged at
error level by `export_mod!` before the mod stops.

### `tick_count() -> i64`
The game's field tick (60 a second); 0 during `kh2_init`. SDK: `kh2mod::tick()`.

### `field_state() -> i32`
Bits: 1 running (the field steps this tick), 2 a menu is open (camp, shop, game over,
settings, the debug menu), 8 the area is changing, and from 1.13 bit 4: a talk window is up
or an event holds the field (a chest's or a summon's camera, a mission's opening or
ending, one of the game's own events). Bit 4 comes **with** bit 1: the field still steps
under a talk or an event, but Sora is not the player's to move, so a mod that takes input
for him checks both. A game from before 1.13 never sets bit 4. A mod is ticked in all of
these; check before acting. Event 15 says when bit 4 comes and goes.
SDK: `Field::now().running() / .menu() / .loading() / .event()` (1.13).

### `screen() -> i32` — 1.3
What the game is showing: 1 the launcher, 2 the title screen, 3 the world map, 4 the field
(a room, Sora on foot), 5 a cutscene played on its own (the Theater, a story scene between
rooms), 6 the ending, 7 the Gummi Ship, 8 a minigame in a room (the field's functions
still answer), 9 loading, 0 not known. SDK: `Screen::now()`, `.in_field()`.

A mod whose `mod.json` says `"api": "1.3"` or later is ticked on every screen, 60 times a second, not only in the field (a mod made for an older API is ticked in the field only, as it was made for). Off the field (screens other than 4 and 8) the tick count is the mod's own count of those ticks, `field_state` is 0, and as during `kh2_init` the player, camera, world and enemy functions answer nothing (`0`, `-2` or empty).

Input, the mouse, `screen`, settings, the cache, needs and logging work everywhere. On the **title screen and the world map** the mod's HUD (`hud_triangles`, `hud_text`, its textures) is drawn over the screen's own, as in the field, and its own sound plays (`sound_play` of its clips, `stream_push`) at the settings' volumes; the HUD is hidden while the Game Settings overlay or a load is up.

Elsewhere off the field (the launcher, cutscenes, the ending, the Gummi Ship) nothing of the mod is drawn or played. Field-only everywhere off the field: the game's own sounds (`sound_game`, `sound_game_id`, `sound_voice`), models and meshes, attacks, the camera, Sora, hidden HUD parts, the held mouse, `save` and `spawn`.

Textures, clips and meshes a mod makes anywhere are kept and reach every screen that shows them. Check `screen` (or `field_state`) before acting.

### `item_name(id, out, cap) -> i32`, `item_find(name_ptr, len) -> i32`, `item_kind(id) -> i32` — 1.3
The game's item names, from the player's own install (its English text, read once when
the field first runs; `-2` before that). Abilities are items: an ability slot's number
(without bit 15, equipped) is its item number. `item_name` writes item `id`'s name
("Potion") and returns its length (`-4` an item with no name); `item_find` gives the
item number of a name, ignoring case (`-4` none; of names the table has twice, the last);
`item_kind` its category (0 consumable, 1 boost, 2–13 weapons, 14 armor, 15 accessory,
16 material, 17 key item, 0x13 ability, ...). For the `save` group's numbers. `item_find`
gives `-1` for an empty name or one over 64 bytes, and reads text that is not UTF-8 with
its bad bytes replaced (no trap).
SDK: `names::item(id)`, `names::find("Potion")`, `names::kind(id)`, `names::ABILITY`,
`names::ability(slot_value)`.

### `item_icon(id) -> i32` — 1.14
Item `id`'s icon, the one the game's menus draw before its name: a number for `hud_icon`.
`-2` before the names are read, `-4` an item with no name. SDK: `names::icon(id)`.

Story flags have no names in the game's data (they are numbers its scripts test), so the
API names none.

### `event_next(out: i32) -> i32`
Takes the oldest event into 32 bytes at `out`; returns 1, or 0 when none is left. Events
queue across ticks (the newest 256 are kept). Every running mod gets every event, whatever
its permissions; only kind 12 goes to one mod alone, the one whose title row it is. The
field makes them, so they come with field ticks (and kind 12 on the title).

| Offset | Type | Field |
| --- | --- | --- |
| 0 | i32 | kind |
| 4 | i32 | a |
| 8 | i32 | b |
| 12 | i32 | c (kind 7: who struck; kind 18: 0 an enemy, 1 another player's Sora; kind 31: the event's name; else 0) |
| 16..32 | 4 × f32 | x, y, z, w (kind 7: where, guarded; kind 31: x the world, y the area; else 0) |

| Kind | Name | a | b |
| --- | --- | --- | --- |
| 1 | area changed | world | area |
| 2 | hit taken (Sora lost HP) | damage | HP left |
| 3 | hit dealt (an enemy lost HP, to anyone's hit) | damage | enemy id |
| 4 | Sora knocked out (HP reached 0) | — | — |
| 5 | enemy defeated | — | enemy id |
| 6 | field started (a = 1) or stopped (a = 0) | running | — |
| 7 | a hit landed (1.3) | damage (0 for none) | who was struck; c = who struck; x, y, z = where; w = 1 guarded, 0 not |
| 8 | the Party list chose a member while a mod manages the party (1.4) | character | — |
| 9 | a member holding Auto Change fell while a mod manages the party (1.4) | character | — |
| 10 | a `party_join` ended (1.4) | character (−1 when its record was not found) | party index, −1 when it could not load |
| 11 | a member left the party (1.4) | character | the index it had, −1 when `party_remove` found no such member |
| 12 | the mod's title row was chosen (1.5) | 1 | — |
| 13 | a talk with a made world's person ended (1.8) | the talk's number (20000 + area × 32 + the person's place in the room's `things`) | world × 256 + area |
| 14 | a row of the mod's own command in the Party row's place was chosen (1.10, `deck_party`) | the row's place in the rows the mod gave | how many rows it gave |
| 15 | a talk or an event took hold of the field or let it go (1.13; `field_state` bit 4) | 1 began, 0 ended | which was up: 1 a talk window, 2 an event, 3 both |
| 16 | Sora's Drive form changed (1.13) | the form now (0 none, 1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final, 6 Antiform) | the form before |
| 17 | Sora's level rose (1.13) | the level now | the level before |
| 18 | the lock-on took another target or let go (1.13) | the target's id as `lock_target` gives it, −1 for none | 1 the player holds the lock, 0 the game picked it; c = 0 an enemy, 1 another player's Sora |
| 19 | Sora cast a spell (1.13) | the game's magic number (0 Fire, 1 Blizzard, 2 Thunder, 3 Cure, 4 Magnet, 5 Reflect) | the spell's level (1 to 3) |
| 20 | an item Sora used took effect (1.13) | the game's item number | — |
| 21 | Sora opened a chest (1.13) | the item it held, −1 for a chest with nothing listed | the chest's object number |
| 22 | Sora took a reaction command (1.13) | the game's command number | — |
| 23 | a save was written from the save screen (1.14) | a count that rises by one with each save of this run of the room | — |
| 24 | a talk with one of the room's people began (1.14) | the talk's number, as `npc_state` gives it | world × 256 + area |
| 25 | a menu came up, gave way to another or went away (1.14) | the menu now | the menu before |
| 26 | a talk window of the mod's own closed (1.15; to that mod alone) | the window's number, as `talk_show` or `talk_choice` gave it | the row decided, counted from 0; −1 a window with no rows read to its end; −2 it never came up, was closed by `talk_close`, or went with its room |
| 27 | the mod's line left the information bar (1.15; to that mod alone) | the line's number, as `info_show` gave it | 0 it scrolled away, 1 another line took its place |
| 28 | Triangle took one of the mod's prompts (1.15; to that mod alone) | the prompt's key | — |
| 29 | a save was loaded (1.15) | the slot | — |
| 30 | a new game was started on the title (1.15) | — | — |
| 31 | a cutscene that takes the room away began, ended or was refused (1.15) | 1 began, 0 ended, 2 refused (to the asking mod alone) | the number `cutscene_play` or `cutscene_play_made` gave the mod that asked for it; 0 for every other mod and for a scene the game started itself. For one of the game's own scenes c = its event's name (up to four ASCII bytes, the first in the lowest byte), x = its world, y = its area; c = 0 for a mod's made scene |
| 32 | the player decided one of the mod's own rows in the command menu (1.16; to that mod alone) | the list: 0 the Attack row (`deck_attack`), 1 Magic, 2 Items (`deck_rows`) | the row's place among the rows that mod gave, from 0 (0 for Attack) |
| 33 | an enemy came into the room (1.17): the room's own as it starts, a wave, one a mod brought | — | its id; x y z = where it stands |
| 34 | a prize orb was picked up (1.17) | the orb's kind (`prize_state`'s numbers) | who took it: 0 Sora, n the party member in slot n |
| 35 | Sora's EXP rose (1.17) | how much | his EXP in all now |
| 36 | the munny changed (1.17) | by how much (below 0 when spent) | the munny now |
| 37 | a party member fell or stood up again (1.17) | the character (`party_member`'s numbers) | 1 down, 0 up again |
| 38 | the game over began, or the player chose Continue on it (1.17) | 0 it began, 1 Continue: the room starts again | — |
| 39 | the room is about to be left: the screen starts to fade for a door, a warp or a world's exit (1.17). Kind 1 follows when the next room starts | the world it leads to | the area; c = the entrance |
| 40 | a summon was called or left (1.17) | 1 called, 0 left | its command, as `deck_command_get` lists it |
| 41 | a party limit began or ended (1.17) | 1 began, 0 ended | its command |
| 42 | Sora has an ability his slots did not hold (1.17) | the ability's item number (`item_name` names it) | — |
| 43 | an item was obtained (1.17) | the item | how: 0 a chest, 1 a prize's box picked up, 2 the story's gift, 3 bought or made in a shop |
| 44 | the room's mission started, was cleared or failed, or the mission a mod asked for does not exist (1.17) | 0 started, 1 cleared, 2 failed, 3 not found (to the asking mod alone) | its number in the room's setup, 0 for one a mod started; c = the end's code when cleared |
| 45 | Sora stands at an exit a mod keeps shut (1.18, `exit_block`); told once a second while he stays | the world it leads to | the area |
| 46 | the mod's own camp page opened or closed (1.20, `camp_entry`); told to that mod alone | 1 the player chose its entry and the page is open, 0 it closed | — |

The menus of a kind-25 event: 0 none, 1 the camp menu, 2 the save and load screen, 3 a
shop, 4 Jiminy's Journal, 5 one of the worlds' own screens (a reaction command or a talk
opens it over the field), 6 the Game Settings overlay, 7 the debug menu, 8 another screen
that holds the field (a tutorial, a mission's choice, the game over screen). A later
version may add numbers: treat one you do not know as 8. SDK: `Event::SaveMade { count }`,
`Event::TalkStarted { talk, world, area }`, `Event::Menu { now, before }` with
`events::Menu`.

Kinds 26 to 28 and a kind-31 refusal go to one mod, the one whose window, line, prompt or ask it was; kinds 29 and 30 and a cutscene's start and end go to every mod. Kinds 29 and 30 are told on the title, as the load or New Game is chosen (before the first room starts), and kind 31 as the room is left and in the first tick of the room that follows: a mod hears them in whichever of its ticks comes next, on any screen.

Kind 32 (1.16) goes to the mod whose row it was: SDK `Event::DeckListRow { list, row }`. Kinds 33 to 44 (1.17) go to every mod, but for a kind-44 "not found". Kinds 35, 36, 37, 39, 40, 41, 42 and 44 are worked out by comparing one field tick with the last, so they also tell what a mod or the debug menu changed (a `munny_set` is a kind 36, `player_exp_add` a kind 35, `ability_slot_set` a kind 42), and a save loaded in between is not a change: its numbers are where the events start from.

SDK (1.17): `Event::EnemyAppeared { enemy, at }`, `PrizeTaken { kind, by }`, `ExpGained { gained, total }`, `MunnyChanged { change, now }`, `PartyDown { character, down }`, `GameOver { retry }`, `Door { world, area, entrance }`, `Summon { began, command }`, `Limit { began, command }`, `AbilityLearned { ability }`, `ItemObtained { item, from }` with `events::Obtained::{Chest, Prize, Story, Shop, Other}`, `Mission { state, id, code }` with `events::MissionEvent::{Started, Cleared, Failed, NotFound}`. Kind 45 (1.18) goes to every mod, whichever shut the exit: SDK `Event::ExitShut { world, area }`.

SDK (1.15): `Event::TalkClosed { window, answer }` with `events::Answer::{Row(n), Read, Dropped}`, `InfoClosed { line, replaced }`, `PromptTaken { key }`, `SaveLoaded`, `NewGame`, `Cutscene { state, ask, scene }` with `events::SceneState::{Began, Ended, Refused}` and `events::GameScene { world, area }` (`.event()` gives the name).

Kinds 15 to 18 are worked out by comparing one field tick with the last, so two changes
inside one tick are one event (or none, when they cancel), and kind 25 the same way.
Kinds 19 to 24 come from the game's own code at the moment it happens. Kind 24 is for the
people the room itself places (kind 13 is a made world's person ending a talk, kind 15
any talk window or event); a talk a story event starts on its own gives only kind 15.

Who, in a kind-7 event: an enemy's id (as `enemy_get` gives it), or −1 Sora, −2 − n
party member n (−2 Donald, −3 Goofy, −4 a world's guest), −32 a code mod's own attack,
−33 another player's Sora (1.7: his Keyblade and body blows strike this game's enemies), −100 not known. Kind 7 comes for each hit as the game lands it: Sora's, the party's and
mods' hits on the room's enemies, the enemies' hits on Sora and the party, and Sora's
guards (w = 1, damage 0). A hit an attack already landed on that target (the same swing
again) is not a new event. Kinds 2 and 3 stay as they were.

Hits are seen as HP going down between ticks, so a guarded hit (no damage) is not an
event, and two hits in one tick are one event with their sum.
SDK: `events::next()`, `events::all()` → `Event::AreaChanged { world, area }`, `HitTaken
{ damage, hp_left }`, `HitDealt { damage, enemy }`, `PlayerKo`, `EnemyDefeated { enemy }`,
`Field { running }`, `Hit { damage, target, attacker, at, guarded }` (1.3; `Who::Sora`,
`Party(n)`, `Enemy(id)`, `Mod`, `Friend` (1.7, another player's Sora), `Unknown`),
`PartyCommand { character }`,
`PartyAutoChange { character }`, `PartyJoined { character, index }`, `PartyRemoved {
character, index }` (1.4), `TitleEntry` (1.5), `TalkEnded { talk, world, area }` (1.8),
`DeckRow { row }` (1.10), and from 1.13 `Scene { began, talk, event }`, `DriveForm { form,
before }`, `LevelUp { level, before }`, `LockOn { target: Option<LockTarget> }`,
`MagicCast { magic, level }`, `ItemUsed { item }`, `ChestOpened { item, object }`,
`ReactionUsed { command }`; `Other { .. }` for a kind the SDK does not know.
`events::NO_CHARACTER` (255) is `PartyJoined`'s `character` when the game's event had −1.

### `random_seed() -> i64`
A number that differs each start (there is no clock). SDK: `kh2mod::random_seed()`.

### `tick_budget(ms: i32) -> i32`
Asks for a longer time limit for the **next** tick only: up to `ms` (1..5000, and no
more than the mod's `limits.init_s`), for loading work that cannot be split across
ticks (building a level's physics when the player starts something). The game waits
for that tick, so players see a pause: keep it rare. At most once every 60 ticks.
Returns 0, `-1` for a time out of range, `-3` when asked again too soon.
SDK: `kh2mod::tick_budget(ms) -> bool`.

---

### `language(out, cap) -> i32` — 1.19
The player's text language as the game's own short code: `us` English, `fr` French, `gr`
German, `it` Italian, `sp` Spanish, `jp` Japanese. Writes up to `cap` bytes and returns
the code's length; 0 for a moment at the start, before the game has read the player's
settings. It changes when the player changes the language in the settings: read it when
a text is made, not once at `init`.

SDK: `text::language() -> Option<String>` (None until it is known). The SDK also reads the mod's own texts by it:
`text::Text::load()` reads `assets/text/<code>.txt` for the player's language, and
`assets/text/us.txt` for every line that file does not have
(`Text::load_from(folder, code)` for another folder and a language the mod picks). A file is lines of `key = text`; a line that starts with `#` is a
note; `\n` in a text is a new line. `texts.get("greeting")` gives the line (the key
itself when no file has it), `texts.with("found", &[("item", name)])` puts `name` in
place of `{item}`.

### `clock_now(out) -> i32` — 1.20
The wall clock at this tick. Writes 12 bytes to `out`: an `i64`, the milliseconds since
1970-01-01 00:00 UTC, then an `i32`, how many minutes the player's local time is ahead of
UTC (behind when below 0). Returns 1 when the local offset is known and 0 when the game
cannot tell it (the `i32` is 0 then, and the time is UTC alone). The game knows it on
Windows; it reads it again every ten seconds, so a clock change or summer time's start is
followed. Every call in a tick gives the same time; in `kh2_init` it is the time then.

It is the player's PC's clock: it can be wrong, it can jump, and two players' clocks
differ. Time what must be exact or the same in every game with ticks (`tick_count`), and
use the clock for what the hour or the day is for: a mod that greets by the time of day,
changes with the date, or says how long ago something happened across sessions.

SDK: `clock::now() -> Clock { unix_ms, offset_minutes: Option<i32> }`, `.utc()` and
`.local() -> Option<DateTime>` (`year`, `month`, `day`, `hour`, `minute`, `second`,
`weekday` with 0 Sunday), and `clock::date_time(seconds)` for any time.

## Input (`input`)

The keyboard, mouse buttons and the first controller, as they were at the start of this
tick. "Pressed" and "released" are measured from tick to tick, so a tap between two
ticks is not missed twice or counted twice. Reading a key does not stop the game seeing
it: to keep a press from Sora, use `control_block` or `control_lock`.

### `key_down(key) -> i32`, `key_pressed(key) -> i32`, `key_released(key) -> i32`

Key codes:

| Codes | Keys |
| --- | --- |
| 1–26 | A–Z |
| 27–36 | Digit0–Digit9 |
| 37–48 | F1–F12 |
| 49–52 | Up, Down, Left, Right |
| 53–57 | Space, Enter, Escape, Tab, Backspace |
| 58–63 | ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight |
| 64–69 | Insert, Delete, Home, End, PageUp, PageDown |
| 70–80 | Minus, Equal, BracketLeft, BracketRight, Semicolon, Quote, Comma, Period, Slash, Backslash, Backquote |
| 81–90 | Numpad0–Numpad9 |
| 91–93 | MouseLeft, MouseRight, MouseMiddle |

SDK: `input::key_down(Key::J)` etc.

### `pad_connected() -> i32`
A controller is connected.

### `pad_down(button) -> i32`, `pad_pressed(button) -> i32`, `pad_released(button) -> i32`
Buttons (Xbox names; South is A on Xbox, Cross on PlayStation): 0 South, 1 East, 2 West,
3 North, 4 L1, 5 R1, 6 L2, 7 R2, 8 Select, 9 Start, 10 L3, 11 R3, 12 Up, 13 Down, 14 Left,
15 Right. SDK: `input::button_down(Button::South)`.

### `pad_axis(axis) -> f32`
0 left stick x (−1 left .. 1 right), 1 left stick y (−1 down .. 1 up), 2 right x, 3 right
y, 4 L2 (0..1), 5 R2 (0..1). No dead zone is applied. SDK: `input::axis(Axis::LeftX)`.

### `bind(name_ptr, name_len, key, button) -> i32`
A named action on a key (0 = none) and/or a pad button (−1 = none); returns its handle
(0, 1, ...) or `-3` past 64. A key or button number out of range counts as none. The name
is for the player; its first 40 characters are kept.
SDK: `Binding::new("Ride", Some(Key::J), Some(Button::L3))`.

From 1.20 the player can change every binding. The game puts each one on a page named **Controls** among the mod's settings pages in the camp menu (the Abilities screen's list, where a mod's own pages are), as two rows: the action's name (about 14 characters of it fit on the row) and, under it, a row named "or".

Each row holds one input, a key, a mouse button or a pad button, and starts as what `bind` was given (the key first, the button second; a binding given one of them has an empty second row). The player picks a row and presses the new input, as for a `"key"` option (Escape leaves the row as it was; a row cannot be emptied).

What they chose is kept in the mod's settings file under the action's name, so it stays when the mod adds or reorders its actions, and it is what `binding_down` and `binding_pressed` read from then on. A page holds 16 actions; more go on "Controls 2", and so on.

A mod needs neither the `settings` permission nor a line in `mod.json` for it. On a game older than 1.20 the binding is the key and button given.

### `binding_down(handle) -> i32`, `binding_pressed(handle) -> i32`
Either of its inputs is held / went down this tick. SDK: `binding.down()`, `.pressed()`.

### `binding_inputs(handle, out) -> i32` — 1.20
The binding's two inputs as the player has them now, to show the right key or button in
a prompt. Writes two `i32` to `out`: each 0 for none, 1 to 93 a key or mouse button (the
key numbers above), or 100 + a pad button's number. Returns 1, or `-1` for a handle that
is not a binding. SDK: `binding.inputs() -> [Bound; 2]` (`Bound::None`, `Bound::Key(n)`,
`Bound::Pad(n)`).

### `action_state(out) -> i32` — 1.20
The game's own actions this tick, whichever device and bindings the player uses: the pad
the game itself makes of the keyboard, the mouse and the controller through the player's
own key and button choices (and their confirm/cancel layout). Read this, not keys, when
the mod means "the player pressed Jump". Writes three `i32` masks to `out`: held, went
down this tick, let go this tick. Returns 1.

| Bit | Action | Bit | Action |
| --- | --- | --- | --- |
| 0x1 | Confirm in a menu, Attack in the field (one button) | 0x100 | Up (the command menu's cursor) |
| 0x2 | Cancel in a menu, Jump in the field (one button) | 0x200 | Down |
| 0x4 | Guard and the other Square abilities | 0x400 | Left |
| 0x8 | The reaction command (Triangle's) | 0x800 | Right |
| 0x10 | Lock-on (R1's) | 0x1000 | The camp menu (Start's) |
| 0x20 | The shortcut menu (L1's) | 0x2000 | The first-person view (Select's) |
| 0x40 | L2's | 0x4000 | L3's |
| 0x80 | R2's | 0x8000 | R3's |

The masks say what the player's devices give, whatever the game does with it: they are
still read while a mod holds Sora (`control_lock`), blocks a button (`control_block`),
or has its camp page open, and on every screen. Reading them takes nothing from the
game. In a run of the game that nobody plays (its unattended test runs) they are all 0:
those runs press nothing on a device.

SDK: `input::actions() -> Actions { held, pressed, released }` with
`.held(action::JUMP)`, `.pressed(..)`, `.released(..)`; the bits are `input::action::`
`CONFIRM` (= `ATTACK`), `CANCEL` (= `JUMP`), `GUARD`, `REACTION`, `LOCK_ON`, `SHORTCUTS`,
`L2`, `R2`, `UP`, `DOWN`, `LEFT`, `RIGHT`, `PAUSE`, `VIEW`, `L3`, `R3`.

### `action_sticks(out) -> i32` — 1.20
The move stick and the camera stick as the game reads them: four `f32` to `out`, move x
and y, then camera x and y. Right is +x; forward (the move stick) and up (the camera
stick) are +y. Each is −1 to 1 and 0 inside the game's own dead zone; the keyboard's
move keys count as the move stick. Returns 1. Unlike `pad_axis`, this is the stick after
the player's devices and bindings. SDK: `input::action_sticks() -> ([f32; 2], [f32; 2])`.

### `pad_count() -> i32` — 1.13
How many controllers are connected. The `pad_` functions above read pad 0.
SDK: `input::pad_count()`.

### `pad_state(index, out) -> i32` — 1.13
One controller's state, for a second player's pad: 28 bytes at `out`, the buttons held as
a `u32` (bit n is button n of the list above) and the six axes as `f32` (in `pad_axis`'s
order). 1, or 0 for an index past the last pad. It gives no presses or releases: compare
one tick's buttons with the last. The order of the pads is the order the system reported
them in and can change when one is unplugged. SDK: `input::pad(index) -> Option<PadState>`
(`.down(Button)`, `.axis(Axis)`).

### `pad_rumble(index, strong, weak: f32, ticks) -> i32` — 1.13
Runs a controller's motors for `ticks` (1 to 600): `strong` is the low, heavy motor and
`weak` the high, light one, each 0 to 1 (kept to that). 0, `-1` a number that is not finite
or `ticks` out of range, `-4` no such pad, `-3` past 4 a tick. Rumbles add up with the
game's own (an event's rumble). SDK: `input::rumble(index, strong, weak, ticks)`.

### `text_typed(out, cap) -> i32` — 1.13
What the player typed since the last tick as UTF-8 text, with the keyboard's layout and
Shift applied: for a mod's own text box. Writes up to `cap` bytes (to the end of a whole
character) and returns the full length in bytes. No control characters: Enter, Backspace,
arrows and the rest are keys (`key_pressed`). At most 64 characters a tick. The game's
own screens still get the same keys, so take text only while the mod's box is open, and
take the keyboard with it (`text_capture`, below; before 1.22 a held title was the only
place where no letter did anything else). SDK: `input::typed() -> String`.

### `text_capture(on: i32)` — 1.22
While on, the keyboard and the pads' buttons are the mods' alone, on every screen, until
`text_capture(0)`: the game reads none of them, so a letter typed opens no menu, moves nobody
and does not read the mods again (Shift+R), and a mod may pick letters with the D-pad while
the command menu stands still. `key_down`, `key_pressed`, `bind`ed keys, `text_typed` and the
`pad_*` functions go on as ever; `action_state` is the game's own reading and holds nothing
from them. A key or a button still down when the box closes stays hidden from the game until
it is let go, so the Enter that sent a text does not attack. The mouse and the pads' sticks
stay the game's: hold Sora with `control_lock` as well. Turn it on as the box opens and off
as it closes; a mod that stops, or a field that stands still for half a second, gives all of
it back.
SDK: `input::capture_text(on)`.

### `touch_count() -> i32`, `touch_state(index, out) -> i32` — 1.14
The fingers on a touch screen this tick (a phone or a tablet; a PC with a touch screen
too). `touch_state` writes 16 bytes at `out`: the finger's id (`i32`, the same while it
stays down), its phase (`i32`: 1 it came down this tick, 2 it is down, 3 it went up this
tick) and where (`f32` x, y, in the HUD's coordinates as `pointer` gives the mouse); 1, or
0 for an index past the last. At most 16 fingers. Read on every screen. On a PC with no
touch screen the count is 0. The game's own touch controls still get the same fingers
(as `text_typed`'s keys reach the game's screens), so draw a mod's touch buttons away
from them. SDK: `input::touches() -> Vec<Touch>` (`id`, `phase: TouchPhase`, `x`, `y`).

### `title_release()` — 1.5
Gives the title screen back after the mod's title row (below) was chosen. Takes effect
after this tick; for 150 ms after it the title does not read a held confirm or back
again. SDK: `kh2mod::title::release()`.

**The title row.** A mod whose `mod.json` has `"title_entry": "LABEL"` (with the `input` permission) gets a row of its own on the game's title screen, right after LOAD: the label is drawn with the title's own row letters and moves with the title's cursor, sounds and confirm like the other rows.

(It is the title the launcher starts, which the game's code calls the sandbox title; a program started by hand without `--sandbox` has no mod row.) Only the first mod in the Mods screen's order that is on and has a `title_entry` gets one; a label the title's letters cannot spell (they are A to Y without F and J, and spaces; lower case reads as capitals; at most 14 characters) is left out with a line in the log.

If the mod has a `"needs"` file the game cannot find, choosing the row first opens the system's file picker for it (see Needs). Choosing it plays the title's confirm sound and sends the mod event 12; from then on the title ignores its own input (the cursor, confirm, back, Esc and the Game Settings overlay) until the mod calls `title_release`, or stops.

The mod draws its own screen with the HUD functions meanwhile (the title screen draws a mod's HUD, see `screen`).

### `mouse_delta(out) -> i32` — 1.1
Writes how far the mouse moved since the last tick, in window pixels (x right, y down;
2 × `f32`), and returns 1. It counts motion while the pointer is held (below) too.
SDK: `input::mouse_delta() -> (f32, f32)`.

### `mouse_capture(on: i32)` — 1.1
While on, the window holds the mouse and hides its pointer whenever the field runs (a
menu gets it back), until `mouse_capture(0)`. For a first-person view turned by the
mouse. SDK: `input::capture_mouse(on)`.

### `mouse_position(out) -> i32` — 1.3
Writes where the pointer is on the HUD canvas (2 × `f32`, the space `hud_triangles` and
`hud_text` draw in: 0, 0 to 1280, 720 over the 16:9 picture, beyond on a wider window)
and returns 1; 0 (nothing written) while the pointer is outside the window or held by
`mouse_capture`. Clicks are the key codes 91–93 (MouseLeft, MouseRight, MouseMiddle).
For a menu of the mod's own: draw it with `hud`, test the pointer against it.
SDK: `input::mouse_position() -> Option<(f32, f32)>`.

### `mouse_wheel() -> f32` — 1.3
How far the wheel turned since the last tick, in lines (up positive). SDK:
`input::mouse_wheel()`.

---

## Player (`player`)

Sora at the start of this tick, before he moves. With no Sora (before the field starts,
off the field, during `kh2_init`) the whole-number reads return `-2`, the reads that write
a block return 0 and write nothing, and `player_yaw` returns 0: each row says which.

| Function | Returns | SDK |
| --- | --- | --- |
| `player_present() -> i32` | 1 once the field runs, 0 with no Sora | `player::present()` |
| `player_position(out: i32) -> i32` | writes 3 f32 (his feet); 1, or 0 none | `player::position()` |
| `player_yaw() -> f32` | facing, radians; 0 with no Sora | `player::yaw()` |
| `player_velocity(out) -> i32` | 3 f32: his move since the last tick, units per tick; 1, or 0 none | `player::velocity()` |
| `player_grounded() -> i32` | 1 on the ground (not in a jump, fall, air attack, glide or aerial dodge), 0 in the air, `-2` none | `player::grounded()` |
| `player_hp() / player_max_hp() -> i32` | HP; `-2` none | `player::hp()`, `max_hp()` |
| `player_mp() / player_max_mp() -> i32` | MP; `-2` none | `player::mp()`, `max_mp()` |
| `player_level() -> i32` | level; `-2` none | `player::level()` |
| `player_action() -> i32` | what he is doing (table below); `-2` none | `player::action()` |
| `player_action_detail() -> i32` | the action's own number (an attack's record, a growth motion), −1 when the action has none; `-2` no Sora | in `Action` |
| `player_action_name(out, cap) -> i32` | e.g. `Attack(3)`; length, `-2` none | `player::action_name()` |
| `player_root(out) -> i32` | 16 f32: his model's root in the world (position and turn), as last drawn; 1, or 0 none | `player::root()` |
| `player_bone_count() -> i32` | bones of his model (P_EX100 and its Drive forms); `-2` none | `player::bone_count()` |
| `player_bones(out, first, count) -> i32` | 16 f32 each: bone matrices in the root's space, as last drawn; how many written, `-2` none, `-1` a negative `first` or `count` | `player::bones()` |
| `player_rest_bones(out, first, count) -> i32` | the same in the bind pose | `player::rest_bones()` |
| `player_bone_parents(out, first, count) -> i32` | an i32 each: parent bone, −1 for a root; how many written, `-2` none, `-1` a negative `first` or `count` | `player::bone_parents()` |
| `player_weapon_model(out, cap) -> i32` — 1.1 | the model name of the Keyblade in his hand (`W_EX010` is the Kingdom Key; a Drive form's own), for `model_show`; length, `-2` none | `player::weapon_model()` |

A bone's world matrix is `root × bone`. Bones are numbered in the model's own order
(KH2 bones have no names).

The SDK's older wrappers hand these numbers on as they are: `player::hp()` is `-2` with no
Sora, `player::position()` is `[0, 0, 0]`. Check `player::present()` first.

Actions (`player_action`): 0 Idle, 1 Walk, 2 Run, 3 Jump, 4 Fall, 5 Land, 6 Attack,
7 AirAttack, 8 Cast, 9 AirCast, 10 Hurt, 11 StanceSwitch, 12 Guard, 13 GuardRecoil,
14 WallRecoil, 15 Item, 16 Drive, 17 DriveIn, 18 HighJump, 19 Growth (Aerial Dodge, Quick
Run, Glide, Dodge Roll; detail = motion), 20 Scripted (detail = motion). A combo's next
swing is a new attack record, so `Attack(n)` changes.

---

## Control (`control`)

### `control_lock(on: i32)`
Sticky. While on, no stick, button, command or spell reaches Sora (as when the game
holds him in a cutscene). Menus still open. SDK: `control::lock(true)`.

### `control_block(mask: i32)`
Sticky. These game buttons do nothing for Sora until changed: 1 move (the stick), 2
attack, 4 jump, 8 guard (Square), 16 commands (magic, items, shortcuts, Drive), 32 the
reaction command. `control_block(0)` frees them. SDK: `control::block(control::ATTACK)`.

### `player_hide_weapon(on: i32)` — 1.1
Sticky, like `control_lock`: until `player_hide_weapon(0)` or the mod stops, the Keyblade
in Sora's hand is not drawn (nor a Drive form's second Keyblade, nor its swing trail). Only
the drawing: his swings still strike. A Limit that throws the Keyblade still shows it.
SDK: `control::hide_weapon(true)`.

### `player_set_position(x, y, z: f32) -> i32`
Puts Sora there after his move this tick (the mod has the last word). Only while the
field runs (asked in a menu or a load it is dropped, still returning 0). `-1` for a value
that is not finite. SDK: `control::set_position([x, y, z])` (it does not hand the code on).
To hold him in place, call it every tick (and lock control).

### `player_set_yaw(yaw: f32) -> i32`
His facing after his move this tick. 0, `-1` for a value that is not finite. SDK:
`control::set_yaw(y)`.

### `player_set_pose(ptr: i32, count: i32) -> i32`
Sticky. Draws Sora in this pose from the next frame until changed: `count` matrices of
16 f32 (64 bytes each), each bone in the root's space as `player_bones` gives them;
`count` 0 gives the pose back to the game. The pose must hold every bone (a different
count is ignored), up to 1024. Only on the GPU skinning path (the default); with
`KH2RW_CPU_SKIN` set it has no effect. The game's own motion keeps running underneath
(effects and hit volumes follow it). 0, `-3` more than 1024 bones (`model_pose`, whose cap
is 512, answers `-1` there), `-1` a matrix that is not finite. SDK:
`control::set_pose(&bones)`, `control::clear_pose()`.

### `deck_party(label: i32, label_len: i32, rows: i32, rows_len: i32) -> i32`
1.10. Sticky. The second command deck's Party row shows the mod's own command instead:
`label` (UTF-8, at most 40 bytes) on the row, with Party's icon, and the rows (UTF-8,
one per line, `\n` between them, empty lines dropped; at most 128 rows of 40 bytes) in
the list it opens, drawn and sounded as the game's own lists (a long one scrolls). With
no rows the row is greyed. Choosing a row sends event 14 with its place; the game does
nothing else with it. A letter the game's font has no picture for shows as a space.
`label_len` 0 gives the game its Party row back. When two mods ask, the first one in the
mods' order has the row. 0; `-3` (not `-1`) a label or row over 40 bytes, more than 128
rows, or rows of more than 5248 bytes together. Text that is not UTF-8 traps. SDK:
`deck::replace_party(label, &rows)`, `deck::restore_party()`.

### Talk windows — 1.15

The game's own talk window (the one the room's people speak in) with the mod's text: the
room's window art and font, the game's opening and closing, its page arrow and its choice
rows. While it is up the field is held as in a talk: `field_state` bit 4 is set, event 15
comes and goes, Sora cannot be moved and the game's own talks and reaction commands wait.
The player reads it with the game's own buttons (Confirm for the next page and to decide a
row, up and down to choose).

A window needs a room with the talk window's art (every room of a world has it; the title,
the world map and the bare test arena do not) and a free field: no menu, no event, no talk
of the game's, no duel. One window a mod at a time, and one mod's window on the screen at a
time.

### `talk_show(text_ptr, len) -> i32` — 1.15
Opens a window with `text` (up to 1024 bytes). A line feed starts a new line, a form feed
(`\x0c`) a new page; a line too wide for the window is not wrapped, so break lines
yourself (about 40 letters a line reads well). Characters the game's font lacks are left
out. Returns the window's number (1 and up, a new one each time), which event 26 carries
when the window has closed: b = −1 when the player read it to its end.

`-1` no text or a text too long, `-2` the room cannot show one now, `-3` the mod already
has a window up (wait for its event 26). A window asked for in the same tick as another
mod's, or in the tick a talk of the game's began, never comes up: event 26 with b = −2.

### `talk_choice(text_ptr, len, rows_ptr, rows_len) -> i32` — 1.15
The same window with choice rows under the text: `rows` is one to four rows, one a line
(a line feed between them), each up to 64 bytes and not empty. The player chooses with up
and down and decides with Confirm; event 26's b is the row decided, counted from 0. Put the
question on the text's last page: the rows show on the page they follow. Returns as
`talk_show`; `-1` also for more than four rows or an empty or too long row.

### `talk_close() -> i32` — 1.15
Closes the mod's own window without waiting for the player (it closes as soon as it has
opened; event 26 comes with b = −2). 0, or `-2` when the mod has no window up.

SDK: `talk::show(text) -> Result<u32, Error>`, `talk::choice(text, &["Yes", "No"])`,
`talk::close() -> bool`; the answer comes as `Event::TalkClosed { window, answer }`.

### Triangle prompts — 1.15

A point of the mod's own that offers a reaction command, as a person of the room offers
Talk: while Sora stands inside it and is turned toward its centre, the command menu shows
the prompt's label on Triangle with the game's own marker over the point, and a press of
Triangle gives the mod event 28 with the prompt's key. Nothing else happens on the press:
what the prompt does is the mod's to carry out (open a talk window, play a cutscene, hand
over an item).

The game's own rules for Talk apply, since the prompt is offered through the same row of
the game's reaction table: it is not offered in a talk or an event or in a room's first
seconds, and it shows dimmed (and cannot be taken) while Sora cannot act or once a battle
is won; when an enemy's or a person's command is offered too, the game's own scoring picks
one (the nearer and better faced). A game without the reaction commands' table gives
`-2`.

### `prompt_set(key, label_ptr, len, x, y, z, radius, height: f32) -> i32` — 1.15
Places the mod's prompt `key` (the mod's own number), or moves and relabels the one it
already has: a sphere of `radius` at `x, y, z`, or with `height` > 0 an ellipsoid of that
radius and half-height. `label` is one line of up to 40 bytes, shown in the command menu's
own font. A prompt **stands until the mod clears it or the room changes** (an area change
clears every prompt: place them again after event 1). Centre it at about Sora's chest
height (80 units over the floor), not on the floor.

0; `-1` no label, a label with a line feed or too long, a centre not finite, a radius not
in 0 < r ≤ 5000 or a height not in 0..5000; `-2` the room has no reaction commands; `-3`
past 16 prompts.

### `prompt_clear(key) -> i32` — 1.15
Takes the prompt away. 0, or `-2` when the mod has no prompt of that key.

SDK: `prompt::set(key, label, centre, radius) -> Result<(), Error>`,
`prompt::set_tall(key, label, centre, radius, height)`, `prompt::clear(key) -> bool`;
`Event::PromptTaken { key }`.

### Sora's commands from code — 1.16

A mod can have Sora take the game's own commands: an attack, a spell, an item, a Drive form, a summon, a party limit, the reaction command on offer. Each is an **ask for this tick**. The field takes it where the player's own press would be taken, and the game's own checks then decide: a spell needs its MP and a moment Sora can cast in, an item its slot and the ground, a Drive its gauge and the party, and a Drive form that greys Magic or Items refuses those from a mod too.

**A return of 0 means the ask was taken, not that Sora did it.** What he did comes as the game's own events (19 a spell cast, 20 an item used, 16 the Drive form, 22 a reaction command used) and in `player_action`; an ask the game leaves is gone, so ask again on a later tick, as a player presses again.

All of them return `-2` while Sora takes no command: a menu, a load, a talk or an event
holds the field, he is down, or the room is another player's. `control_lock` and a block
of the commands (`control_block` bit 16) hold a mod's asks as they hold the player's.
When the player's own command and a mod's come on one tick, the player's goes first.

### `player_attack(record) -> i32` — 1.16
Sora starts attack `record` of his set: the number `player_action_detail` gives while he
swings one (`Attack(n)`, `AirAttack(n)`; they change with his Keyblade's set and his
Drive form). It starts **at once**, as the game's scripts start one, with its hop toward
the target, when he could take a command (not out of a hurt motion or in the middle of
another swing's locked frames), and it does not count the combo on. A number his set has
not got does nothing. 0; `-1` a negative number; `-2`.

### `player_cast(magic, target) -> i32` — 1.16
Sora casts `magic` (0 Fire, 1 Blizzard, 2 Thunder, 3 Cure, 4 Magnet, 5 Reflect) at the
level he has it. `target` is for Cure: 0 Sora, 1 the first party member in the field, 2
the second, 3 the third (a member who is down or away leaves the cast out); other spells
take the lock-on as always. 0; `-1` another magic or target; `-2`; `-4` the spell is not
learnt.

### `player_use_item(item) -> i32` — 1.16
Sora uses `item` (the game's item number) from the first of his battle item slots that
holds it, on himself. 0; `-1` not a number of an item; `-2`; `-4` none of his slots
holds it (`equipment(3, ..)` lists them).

### `drive_change(form) -> i32` — 1.16
Sora changes into Drive form `form` (1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final) as
the Drive list's row does, or with 0 reverts. The game refuses what its list would show
dimmed (no gauge, no party member to give, a form not owned, a battle that bars it).
Antiform is the game's own chance, never asked for. 0; `-1` another number; `-2`.

### `deck_command_count() -> i32`, `deck_command_get(index, out) -> i32`, `deck_command(command) -> i32` — 1.16
The second deck's commands as the game lists them now: the summons the save has charms
for, the party limits the party, the world and Sora's abilities allow, and Dismiss while
a summon is out (then no summon is listed). `deck_command_get` writes 4 × `i32` for
entry `index`: the game's command number, its kind (1 a summon, 2 a party limit, 3
Dismiss), 1 when the list would let the player decide it now and 0 when it shows dimmed,
and a summon's cost in Drive bars; it returns 1, or 0 past the end. `deck_command` has
Sora decide one: the summon is called, the limit starts, the summon is dismissed. 0;
`-1` not a command number; `-2` listed but dimmed, or Sora takes no command; `-4` not
listed now. A room with no second deck lists nothing.

### `reaction_take() -> i32` — 1.16
Takes the reaction command the game offers now, as a press of Triangle does: an enemy's,
a person's Talk, a chest, a mod's own prompt (`prompt_set`). Returns the command's
number (≥ 0) when one is on offer and can be taken, `-2` with none, with a dimmed one,
or while the field does not run. Event 22 (or 28 for a mod's prompt) says it was used.

SDK: `act::attack(record)`, `act::cast(Magic::Fire)`, `act::cast_on(Magic::Cure, target)`,
`act::use_item(item)`, `act::drive(form)`, `act::revert()`, `act::deck_commands() ->
Vec<DeckCommand>` (`command`, `kind: DeckKind::{Summon, PartyLimit, Dismiss}`, `usable`,
`cost`), `act::deck_command(command)`, `act::reaction() -> Option<u16>`; all the others
`-> Result<(), Error>`.

### `player_tune(what, percent) -> i32` — 1.16
Holds one of Sora's movement numbers at `percent` of the game's own, 10 to 500: `what` 0
his walking and running speed, 1 the height of his jump (High Jump's levels too), 2 his
fastest fall. **It holds until the mod changes it or stops** (100 lets it go), it is
never written to the save, and several mods' percents multiply. It changes this game's
own Sora only. Gravity itself is not changed: it is one number shared by Sora, the
party, the enemies and the prize orbs. 0; `-1` another `what` or a percent out of range.

### `ability_grant(ability, on) -> i32` — 1.16
Sora has `ability` (its item number: `item_find("High Jump LV1")`) while the mod holds
it, as if it were equipped in a slot at no AP: the game adds it when it builds his
abilities (after a camp menu closes, a Drive change, an equipment change), so a growth
ability's level, a combo's extra swing or a support ability's rate count as the game's
own would. His ability slots, his AP and the save are not touched, and the ability is
gone when the mod lets go (`on` 0) or stops. An ability held twice by two mods counts
once. 0; `-1` not an ability number (1..32767); `-2` letting go of one the mod does not
hold; `-3` past 32 held. A number that is not an ability of the game's table is held
and adds nothing.

### `field_speed(percent, ticks) -> i32` — 1.16
The field runs at `percent` of its speed for `ticks` ticks of real time: **10 to 100**
is slow motion (at most 600 ticks), **0** stops it (a hit stop, at most 60 ticks). Sora,
the party, the enemies, the effects and the room's clocks slow together, because the
field takes fewer of the game's ticks; the HUD, the menus, the mods' own ticks and sound
go on, and `tick_count` slows with the field. While it lasts `field_state` still says
the field runs. A new call replaces the mod's own last one; of several mods' the slowest
holds; under a mission's own slow motion the two multiply. 0; `-1` a percent of 1 to 9
or over 100, or ticks out of range; `-2` while the field does not run, or in a duel
(`duel_speed` is the duel's own).

SDK: `act::tune(Tune::Speed | Tune::Jump | Tune::Fall, percent)`,
`act::grant_ability(ability)`, `act::drop_ability(ability) -> bool`,
`act::slow_motion(percent, ticks)`, `act::hit_stop(ticks)`.

### `deck_rows(list, rows_ptr, len) -> i32`, `deck_attack(label_ptr, len) -> i32` — 1.16
The mod's own rows in the first deck. `deck_rows` puts up to 4 rows (one a line, each up
to 40 bytes) **after the game's own rows** of the Magic list (`list` 1) or the Items list
(`list` 2); no rows takes them away. They show in the game's list art the next time the
list opens (a long list scrolls), a list with only a mod's rows still opens, and the
game's own rows keep their places and colours. `deck_attack` puts the mod's label **in
the Attack row's place** (an empty label gives Attack back): while it holds, a press on
that row does not make Sora attack.

Deciding one of the rows gives the mod event 32 (a = the list, b = the row among the
mod's own) and nothing else: what the row does is the mod's to carry out (`player_cast`,
`attack_sphere`, a talk window). Both hold until changed. Limit Form's Limit list (in
Magic's place), a ride's or a limit's rows in Attack's place and the L1 shortcuts are the
game's own and carry no mod rows. Text the game's font has no letter for shows as a
space. 0; `-1` another list, an empty row, or a label with a line feed; `-3` more than
4 rows or a row over 40 bytes.

SDK: `deck::magic_rows(&["Row"])`, `deck::item_rows(&[..])`, `deck::attack_label(Some("Label")
| None)`; `Event::DeckListRow { list: deck::List::{Attack, Magic, Items}, row }`.

### `shop_open(signal) -> i32` — 1.17
Opens one of the game's shops over the field, as talking to its shopkeeper does: the shop
screen with what that shop sells now (`shop_goods`, World), the player's munny and stock,
and its Buy, Sell and (for a Moogle) Synthesize pages. `signal` is a shop's number from
`shop_signal`. 0 asked, `-4` no shop has that number, `-2` while a menu, a talk or an
event holds the field, while it loads, or off it. The screen is the game's: it closes
when the player leaves it, kind-25 events tell both (menu 3), and what was bought is told
by kind 43 and kind 36. One shop a tick for all mods (the first mod in the order that
asks). SDK: `control::shop_open(shop)`.

### `player_set_hp(hp: i32)`, `player_set_mp(mp: i32)`
Sets HP / MP this tick, before Sora moves (kept to 0..max). At 0 HP the game's own
knock-out rules take it from there. SDK: `control::set_hp(n)`, `control::set_mp(n)`.

---

## Camera (`camera`)

### `camera_get(out: i32) -> i32`
16 f32: the camera's transform in the world as last drawn (it looks along its −Z, +Y is
up). 1, or 0 none. SDK: `camera::matrix()`, `camera::position()`.

### `camera_fov() -> f32`
Vertical field of view, radians. SDK: `camera::fov()`.

### `camera_set_look(eye x, y, z, target x, y, z, fov: f32) -> i32`
Sticky. Every frame the camera sits at `eye` looking at `target` (up is +Y) with this
vertical field of view (0.01..3.1 radians), until changed or released.
SDK: `camera::look_at(eye, target, fov)`.

### `camera_set_matrix(ptr: i32, fov: f32) -> i32`
Sticky. The camera's whole transform (16 f32). SDK: `camera::set_matrix(&m, fov)`.

### `camera_release()`
Gives the camera back to the game. SDK: `camera::release()`.

The override is applied after the game's own camera each frame, so the game's camera
keeps following Sora underneath and takes over cleanly on release.

---

### `camera_shake(strength: f32, ticks) -> i32` — 1.19
Shakes the camera as the game's own hits and landings do: `strength` in field units (0 to
100) dying away over `ticks` (1 to 600). 0; `-1` a strength or a time out of
range; `-2` unless the field runs. SDK: `camera::shake(strength, ticks)`.

## HUD (`hud`)

The mod's drawing lies over the 3D scene and the game's HUD, under the game's menus. Its
text lies over its shapes.

### `hud_canvas(out: i32)`
4 f32: the visible canvas, left, top, right, bottom. 0, 0, 1280, 720 at 16:9. SDK:
`hud::canvas()`.

### `texture_create(width, height, rgba_ptr, len) -> i32`
Uploads a picture (`len` = width × height × 4, rows top to bottom, straight RGBA, up to
2048 a side, 64 per mod); returns its id (1, 2, ...) or `-1`/`-3`. Linear filtering,
clamped at the edges. SDK: `hud::Texture::new(w, h, &rgba)`.

### `texture_update(id, rgba_ptr, len) -> i32`
Replaces its pixels (same size). 0, `-4` a texture the mod does not have (never made, or
deleted), `-1` a `len` that is not its width × height × 4. SDK: `texture.update(&rgba)`. A
texture updated every tick costs an upload every tick; keep it small.

### `texture_delete(id) -> i32`
0, `-4` a texture the mod does not have. SDK: `texture.delete()`.

### `texture_load(file_ptr, len, out) -> i32` — 1.13
The same as `texture_create` for a picture file the mod hands over, which the game
decodes: a `.png` (8 bits a channel; a 16-bit or animated one is refused) or a `.dds`
(DXT1, DXT3, DXT5, or plain pixels of 8 to 32 bits; only its largest level is used). At
most 16 MiB and 2048 a side. Writes 2 × `i32` at `out`: width, height. Returns the
texture's id; `-1` for bytes that are no such picture (the log says why) or a `len` out of
range; `-3` for a picture over 2048 a side (told from the file's header, before anything
is decoded) or past the 64 textures. Decoding runs inside
the call and counts against the mod's time: load pictures in `kh2_init`, or ask for a long
tick with `tick_budget` first.
SDK: `hud::Texture::load(&bytes) -> Result<(Texture, [width, height]), Error>`.

### `texture_asset(path_ptr, len, out) -> i32` — 1.13
The same for one of the mod's own files, by its path under `assets/`
(`images/icon.png`): the game reads the file and decodes it, so the bytes never pass
through the mod's memory. Returns as `texture_load`, and `-4` for a file the mod does not
have, `-1` for a path that is not a plain one, `-3` also for a file over 16 MiB, `-5` when
the file cannot be read. See [The mod's own files](#the-mods-own-files-assets-no-permission--113).
SDK: `hud::Texture::from_asset("images/icon.png")`.

### `hud_triangles(texture, vertices_ptr, count, blend) -> i32`
Draws `count` vertices (a multiple of 3) as triangles with texture `texture` (0 = plain
white). Each vertex is 20 bytes: x, y (canvas), u, v (0..1 across the texture), f32 each,
then the colour `u32` 0xRRGGBBAA (multiplied with the texture). `blend` 0 covers (alpha),
1 adds light. Up to 20,000 vertices a tick. Draws keep their order. 0, `-1` a count that
is negative or no multiple of 3 or a position that is not finite, `-3` past the 20,000,
`-4` a texture the mod does not have.
SDK: `hud::triangles(Some(t), &vertices, false)`, `hud::rect(x, y, w, h, color)`,
`hud::image(t, x, y, w, h, tint)`, `hud::image_part(t, x, y, w, h, uv, tint)`.

### `hud_text(x, y, size, rgba, align, face, ptr, len) -> i32`
Text with its top at `y`, `size` canvas units tall (1..400). `align` 0 starts at x,
0.5 centres on x, 1 ends at x. Faces: 0 body, 1 heading, 2 plain, 3 bold, 4 mono (the
system's fonts, as the game's own settings screens use). Up to 200 texts a tick, 500
characters each (a longer text is cut; control characters are taken out). On a window
wider than 16:9, text outside the 16:9 picture is not drawn. 0, `-1` a number that is not
finite or a size outside 1..400, `-3` past 200 texts. Text that is not UTF-8 traps. SDK: `hud::text(x, y, size, color, "...")`, `hud::text_with(.., align, face, ..)`.

### `hud_text_size(size: f32, face, ptr, len, out) -> i32` — 1.13
How much room `hud_text` would give this text: 3 × `f32` at `out`, its width, one line's
height (the step to a next line) and the ascent (from the text's top, the `y` given to
`hud_text`, down to its baseline), in canvas units. The text is cut as `hud_text` cuts it
(500 characters, control characters out), and a character the font lacks takes no room,
as when drawn. 1; `-1` a size outside 1..400. It draws nothing and counts against no
limit, and it works from `kh2_init` on (a menu can be laid out before the first tick). SDK: `hud::text_size(size, face,
"...") -> Option<TextSize>` (`width`, `height`, `ascent`).

### `font_asset(path_ptr, len) -> i32` — 1.14
One of the mod's own fonts: a `.ttf` or `.otf` under the mod's `assets/` folder, by its
path from below it (`fonts/title.ttf`), up to 8 MiB, up to 4 a mod. Returns the font's
number (from 1); the same path again gives the same number. `-1` a name that does not end
in `.ttf` or `.otf`, a bad path, or a file that is not a font the game can read (the log
says so); `-4` a file the mod does not have; `-3` past 4 fonts or over 8 MiB; `-5` when
the file cannot be read; `-2` in a program that draws no text (`mod_compat_check`). It
works on every screen, from `kh2_init` on. A collection file (`.ttc`) gives its first face.

### `hud_text_font(font, x, y, size, rgba, align, ptr, len) -> i32` — 1.14
`hud_text` in one of the mod's own fonts (`font` from `font_asset`) in place of a face of
the game's: the same position, size (1..400), colour, alignment, cut (500 characters) and
limit (200 texts a tick, shared with `hud_text`). A character the font lacks is not drawn
and takes no room. 0; `-1` a font the mod has not loaded, a size out of range or a number
that is not finite; `-3` past the texts.

### `hud_text_font_size(font, size: f32, ptr, len, out) -> i32` — 1.14
`hud_text_size` for one of the mod's own fonts: 3 × `f32` at `out`, the text's width, one
line's height and the ascent. 1; `-1` a font the mod has not loaded or a size outside
1..400.

SDK: `hud::Font::from_asset("fonts/title.ttf") -> Result<Font>`, then
`font.text(x, y, size, color, align, "...")` and `font.text_size(size, "...") ->
Option<TextSize>`.

### The game's own font and icons — 1.14
The font the game's menus and windows use and the small pictures it puts before an
item's name or shows for a button. Both are read from the player's own game when a field
loads, so nothing of the game ships in a mod, and both are there only in a field: on the
title screen, the world map and the other screens these functions answer `-2` and draw
nothing (use `hud_text` or the mod's own font and pictures there).

### `hud_game_text(x, y, size, rgba, align, ptr, len) -> i32` — 1.14
A text in the game's own font, in the mod's draw order. `y` is the line's top and `align`
is `hud_text`'s. At size 18 the font is as the game's menus draw it (a line 24 units
tall); other sizes scale it. White (`0xFFFFFFFF`) is the game's own white. The font has
the letters of the game's language: a letter it lacks, and `{` or `}`, is a space. 0;
`-1` a number that is not finite or a size outside 1..400; `-2` outside a field; `-3`
past 200 texts a tick (`hud_text` and `hud_text_font` count with it). Text that is not
UTF-8 traps.

### `hud_game_text_size(size: f32, ptr, len, out) -> i32` — 1.14
3 × `f32` at `out`: the width of the text drawn by `hud_game_text` at `size`, one line's
height and the ascent. 1; `-1` a size outside 1..400; `-2` outside a field.

SDK: `hud::game_text(x, y, size, color, align, "...") -> Result<()>`,
`hud::game_text_size(size, "...") -> Option<TextSize>`.

### `hud_icon(icon, x, y, size: f32, rgba) -> i32` — 1.14
One of the game's icons as a square of `size` with its top left at `x`, `y`, in the mod's
draw order; white draws it as the game does. The icons, by number:

| Number | Icon |
|---|---|
| 0, 1 | a consumable item (one that goes in a battle slot; one used from the menu) |
| 2 | a document (maps, recipes, reports, key items) |
| 3, 13 | an ability; an equipped ability |
| 4, 5, 6 | a Keyblade, a staff, a shield (14, 15, 16: the same with sparkles) |
| 7, 17 | armor, an accessory |
| 8, 18 | magic; magic that is blocked |
| 9 | a synthesis material (38 to 54: each kind and rank of material) |
| 10, 11 | an exclamation mark, a question mark |
| 12 | a consumable that refills itself |
| 19, 25, 29 | the party, a Drive form, a summon |
| 26, 27, 28 | the party's AI settings: often, sometimes, rarely |
| 55 to 59 | Gummi: paint, ability, ship, block, upgrade |

A button's number comes from `hud_pad_icon`, an item's from `item_icon`. A number with no
picture draws nothing. 0; `-1` a number outside 0..255, a number that is not finite or a
size outside 1..400; `-2` outside a field; `-3` past 256 icons a tick.

### `hud_pad_icon(button, kind) -> i32`, `hud_pad_kind() -> i32` — 1.14
`hud_pad_icon` gives the icon number of one of the game's buttons as a pad of `kind`
shows it (1 Xbox, 2 PlayStation, 3 another pad: plain buttons with one lit). The buttons,
by their PlayStation names as the game's own texts have them: 0 circle, 1 cross, 2
square, 3 triangle, 4 L1, 5 R1, 6 L2, 7 R2, 8 SELECT, 9 START, 10 the D-pad. `-1` for a
button or a kind outside those (a key has no picture: kind 0 gives `-1`). No permission
is checked beyond `hud`, and it answers on every screen.

`hud_pad_kind` says whose pictures the game shows now: 0 the keyboard and mouse were used
last (the game shows key names), 1 an Xbox pad, 2 a PlayStation pad, 3 another pad. 0
outside a field.

SDK: `hud::icon(icon, x, y, size, color) -> Result<()>`, the numbers in `hud::icons`
(`icons::KEYBLADE`, ...), `hud::pad_icon(Button::Cross, PadKind::PlayStation) ->
Option<u8>`, `hud::pad_kind() -> PadKind`, `hud::button_icon(Button::Triangle) -> u8`
(for the pad in use; an Xbox pad's while the keyboard is).

### `hud_clip(x, y, width, height: f32) -> i32`, `hud_clip_clear()` — 1.14
A clip rectangle: everything this mod draws after `hud_clip` (triangles, every kind of
text, icons) is cut to the rectangle, until the next `hud_clip`, `hud_clip_clear` or the
end of the tick. A scrolling list draws all its rows and lets the rectangle cut the ones
that stick out. One rectangle holds at a time (a second `hud_clip` replaces the first,
it does not narrow it), and each mod has its own. 0; `-1` a number that is not finite or
a negative width or height; `-3` past 256 rectangles a tick. It works on every screen.
SDK: `hud::clip(x, y, w, h) -> Result<()>`, `hud::clip_clear()`.

### `info_show(kind, icon, text_ptr, len) -> i32` — 1.15
A line of the mod's own in one of the game's two message places, drawn by the game with
its own art and timing. `text` is one line of up to 120 bytes (characters the game's font
lacks are left out).

- `kind` 0, **the information bar**: the strip across the top of the field that scrolls a
  line of text in, holds it and scrolls it away. `icon` is not used (0). The bar shows one
  line: a new one (a mod's or the game's) replaces the line showing. Event 27 tells the mod
  when its line has gone.
- `kind` 1, **the "Obtained" window**: the lines at the left of the field that name what a
  chest or a prize gave. `icon` 0 shows the text alone; 1 to 255 puts that picture of the
  game's font before it (the numbers `item_icon` gives for an item's own). The lines queue
  behind the game's own and each shows for the game's time; no event comes for them. The
  line is the mod's text as given: write the whole of it ("Obtained the Old Key").

Returns the line's number (1 and up); `-1` a kind not 0 or 1, an icon past 255, no text or
a text too long; `-2` the field HUD is not up (a room started without one, any screen
off the field); `-3` past 4 lines a tick.

SDK: `hud::info_bar(text) -> Result<u32, Error>`, `hud::obtained(icon, text)`;
`Event::InfoClosed { line, replaced }`.

### `hud_hide_game(on: i32)`
Sticky. Hides the game's own HUD (gauges, command menu, lock-on, mission widgets); the
debug menu still shows. The same as `hud_hide(7)` (on) or `hud_hide(0)` (off).
SDK: `hud::hide_game(true)`.

### `hud_hide(mask: i32)` — 1.1
Sticky. Hides these parts of the game's HUD until changed; `hud_hide(0)` shows them all.
It and `hud_hide_game` set the same state: the last call wins.

| Bit | Part |
| --- | --- |
| 1 | the command menu (Attack, Magic, Items, Drive) and its submenus |
| 2 | gauges: Sora's HP, MP and Drive, the party's faces and gauges, the target enemy's HP |
| 4 | the rest: radar, lock-on reticle, EXP/munny/item popups, information bar, level-up and chest panels, a party limit's and a mission's gauges, counters, timers and banners, the Light Cycle's arrows, tutorial windows, balloons and message windows, place name and exit guide, the debug status line |

Only the drawing: a hidden command menu still takes its buttons. To keep them from Sora,
use `control_block(16)` or `control_lock`. The debug menu (F3) always shows.
SDK: `hud::hide(hud::COMMAND_MENU)`, `hud::GAUGES`, `hud::OTHER`, `hud::ALL`.

---

### Layers, clips, covers and the game's HUD parts — 1.19

### `hud_layer(layer) -> i32` — 1.19
Chooses where the draws that follow it this tick go: 0 **over** the game's HUD and under
its menus (where every draw went before 1.19, and where each tick starts), 1 **under**
the game's HUD and over the scene (a marker in the world that the gauges cover), 2 on
**top** of everything, menus and the pause screen too. On the screens outside the field
layer 1 is over the screen's own picture and under what the game draws on it. 0; `-1` a
layer that is not 0, 1 or 2; `-3` past 256 changes of layer a tick. SDK:
`hud::layer(hud::Layer::Under)`.

### `hud_screens(mask) -> i32` — 1.19
Asks for the mod's HUD draws and sounds on screens where mods are otherwise not drawn:
bit 1 a cutscene, 2 the ending, 4 the Gummi Ship. Held until changed (0 takes it back).
The mod's `tick` runs on those screens whatever this is; this only says its draws are
shown there. The field, the title screen and the world map always show them. 0; `-1` a
bit that is none of these. SDK: `hud::screens(hud::ON_CUTSCENE | hud::ON_GUMMI_SHIP)`.

### `hud_clip_push(x, y, width, height: f32) -> i32`, `hud_clip_pop() -> i32` — 1.19
A clip rectangle on a stack: `hud_clip_push` cuts the draws that follow to the rectangle
**and** to the one pushed before it, so a scrolling list inside a window stays inside
both. `hud_clip_pop` goes back to the one under it (or to no clip). The stack is empty at
the start of each tick. `hud_clip` and `hud_clip_clear` (1.14) set and clear one
rectangle without a stack; use one pair or the other in a tick. Push: 0; `-1` a number
that is not finite or a size under 0; `-3` past 16 deep, or past 256 clips a tick. Pop: 0;
`-2` with nothing pushed. SDK: `hud::clip_push(x, y, w, h)`, `hud::clip_pop()`.

### `screen_fade(rgba, ticks) -> i32`, `screen_flash(rgba, ticks) -> i32` — 1.19
A cover over the whole screen. `screen_fade` moves it from what it shows now to `rgba`
(`0xRRGGBBAA`) over `ticks` (0 to 600) and **leaves it there**: `0x000000ff` goes to
black, alpha 0 takes the cover away again. `screen_flash` shows `rgba` at once and fades
it away over `ticks`. One cover a mod; a new call starts from where the cover is. It is
drawn on layer 0 under the mod's own draws of the tick, so the game's menus and layer 2
stay readable over it, and on the screens the mod draws on. The mod does not have to draw
it each tick. 0; `-1` a time out of range. SDK: `hud::fade(color, ticks)`,
`hud::flash(color, ticks)`.

### `hud_part_rect(part, out) -> i32` — 1.19
Where one of the game's own HUD parts is drawn this tick, so a mod can put its own beside
it at any window shape: `out` takes four `f32` (x, y, width, height in canvas units).
`part`: 0 Sora's gauges with his face, 1 the command menu, 2 the navigation map, 3 the
information bar, 4 the locked enemy's HP bar, 5 and 6 the first and second party
member's gauge. 1 with the rectangle; 0 while the part is not on the screen (hidden, or
nothing to show); `-1` a part past 6; `-2` off the field. A part that slides in is where
it is this tick, which can be partly off the canvas. SDK:
`hud::part_rect(hud::Part::Gauge) -> Result<Option<[f32; 4]>, Error>`.

### `map_marker(key, x, y, z: f32, rgba) -> i32`, `map_marker_clear(key) -> i32` — 1.19
A mark of the mod's on the navigation map at a place in the room (field units), in its
colour; calling again with the same `key` moves it. It is drawn as a small square over
the map's picture and is cut off where the map's is. It stays until cleared or until the
room is left. 0; `-1` a number that is not finite; `-2` outside a room; `-3` past 32
marks for one mod. Clear: 0, or `-2` when the mod has no mark under that key. SDK:
`hud::map_marker(key, at, color)`, `hud::map_marker_clear(key)`.

### Video — 1.19

A video plays onto a texture of the mod's, which the mod draws like any other
(`hud_triangles`, a mesh, `model_texture`): full screen, in a window, on a wall. Its
sound plays with it at the player's Sound Effects volume. The files are MP4 with H.264
pictures and AAC sound, the game's own movie format, decoded by Windows' own decoders:
**on other systems a video opens as failed** (state `-4`), so a mod should carry on
without it. Two videos a mod at once.

### `video_open(path_ptr, len, gain: f32) -> i32` — 1.19
Opens a video of the mod's `assets/` folder (`"videos/intro.mp4"`, at most 64 MiB) and
starts it. `gain` 0 to 4 is its sound's level (0 for none). It works on every screen.
Returns the video's number; `-1` a bad path or gain; `-3` two are open or the mod's 64
textures are used; `-4` no such file; `-5` not an MP4 file.

### `video_open_game(name_ptr, len, gain: f32) -> i32` — 1.19
Opens one of the game's own movies by its name in the player's install (the file's name
without its ending: letters, digits and `_`, at most 32), read as the game reads it and
never copied. Only in the field (`-2` elsewhere). A name the game has no movie for gives
state `-4` a moment later. Otherwise as `video_open`.

### `video_texture(id) -> i32`, `video_state(id, out) -> i32`, `video_close(id) -> i32` — 1.19
`video_texture` gives the texture the pictures are put on (nothing is drawn with it until
the first picture; `texture_update` on it is refused; it goes with the video).
`video_state` writes four `i32` to `out`: the state (0 being opened, 1 playing, 2 played
to its end with the last picture left on the texture, `-4` could not be opened or
decoded), the width and height in pixels, and the milliseconds played; it returns 1.
`video_close` ends the video and frees its texture. All three give `-4` for a number that
is not an open video of the mod's. A video ends with the mod.

SDK: `video::Video::open(path, gain)`, `Video::open_game(name, gain)`, `.texture()`,
`.state() -> video::State` (`Opening`, `Playing { width, height, ms }`,
`Ended { width, height }`, `Failed`), `.close()`.

### A camp menu entry and a page of the mod's own — 1.20

A mod can have a row of its own on the camp menu's first screen, after the game's own
(Items, Abilities, ... Settings). When the player chooses it the game hands the screen to
the mod: the camp menu stays up behind and takes no presses, the game stays paused as in
any menu, and the mod draws its page each tick on layer 2 (`hud_layer`, over everything)
and reads the player with `action_state` (which needs `input`). The page is the mod's
whole design: its cursor, its rows, its sounds. It ends when the mod calls
`camp_page_close`, when the camp menu is closed, or when the mod stops.

### `camp_entry(label_ptr, len, help_ptr, help_len) -> i32` — 1.20
Puts the mod's entry in the camp menu, or changes its words: `label` is the row's text
(up to 12 characters, what the row holds), `help` the one line shown at the bottom while
the cursor is on it (up to 48). It holds until changed; an empty label takes the entry out. The camp menu reads
the entries as it opens, so a change shows the next time it is opened. A mod has one
entry. 0, or `-1` for a text too long or with a control character in it. Both are drawn
in the game's menu font, which has letters, digits and common punctuation: a character it
lacks is left out.

### `camp_page_state() -> i32`, `camp_page_close() -> i32` — 1.20
`camp_page_state` is 1 while the mod's page is open (the player chose its entry and it
has not closed), else 0: draw the page on the ticks it is 1. `camp_page_close` closes it:
the camp menu takes the presses again, from the next tick, with its cursor still on the
mod's entry. 0, or `-2` when the page is not open. Close it on Cancel
(`action_state`'s bit 0x2), as every page of the game's does. Event 46 tells the mod
when its page opens and closes.

SDK: `hud::camp::entry(label, help)`, `hud::camp::remove()`, `hud::camp::page_open()`,
`hud::camp::close()`, and `Event::CampPage { open }`.

## Sound (`sound`)

### `sound_create(channels, rate, samples_ptr, frames, loop_start, loop_end) -> i32`
Uploads 16-bit PCM (1 or 2 channels interleaved, 8,000–96,000 Hz); returns its id. A loop
from `loop_start` to `loop_end` (frames, end exclusive) when `loop_start >= 0`. Up to 256
clips and 64 M samples per mod (`-3` past either; a clip is never taken back). `-1` other
channels, another rate or no frames. SDK: `sound::Sound::new(channels, rate, &samples, loop)`.

### `sound_load(file_ptr, len, loop_start, loop_end, info_out) -> i32` — 1.3
The same as `sound_create` for a sound file the mod hands over, which the game decodes: a
`.wav` (RIFF WAVE of 8, 16, 24 or 32-bit integer PCM, or 32-bit float) or an `.ogg` (Ogg
Vorbis, decoded as the game's own music is), mono or stereo, 8,000–96,000 Hz, up to ten
minutes and 64 MiB. Writes 3 × `i32` at `info_out`: channels, rate, frames. The loop is in
frames, as `sound_create`'s. Returns the clip's id, `-1` for a file the game cannot read
(the log says why), `-3` past the clip limits. Decoding runs inside the call and counts
against the mod's time: a few milliseconds for each second of Vorbis, so load sounds in
`kh2_init`, or ask for a long tick with `tick_budget` first. The file can be part of the
module (`include_bytes!`), the mod's cache, or a `need`; for a file in the mod's `assets/`
folder use `sound_asset`.
SDK: `sound::Sound::load(&bytes, loop) -> Option<(Sound, frames)>`.

### `sound_asset(path_ptr, len, loop_start, loop_end, info_out) -> i32` — 1.13
The same as `sound_load` for one of the mod's own files, by its path under `assets/`
(`sounds/jump.ogg`): the game reads the file and decodes it, so the bytes never pass
through the mod's memory. Returns as `sound_load`, and `-4` for a file the mod does not
have, `-1` for a path that is not a plain one, `-3` also for a file over 64 MiB, `-5` when
the file cannot be read. See [The mod's own files](#the-mods-own-files-assets-no-permission--113).
SDK: `sound::Sound::from_asset("sounds/jump.ogg", loop) -> Result<(Sound, frames), Error>`.

### `sound_play(id, gain, pitch, pan: f32) -> i32`
Starts it; returns the voice. `gain` 1 as recorded (0..4), `pitch` 1 as recorded
(0.125..8, also the speed), `pan` −1 left .. 1 right (each kept to its range). Plays on
the effects volume; the game's voice limit drops the oldest voice. `-1` an id that is no
clip of the mod's, or a number that is not finite. SDK: `sound.play(gain, pitch, pan)`.

### `sound_play_at(id, gain, pitch, x, y, z: f32) -> i32` — 1.13
Starts a clip at a place of the room, heard from the camera by the rule the game uses for
its own placed sounds: full volume within 560 units of the camera, falling in a line to
silence at the room's sound range (3550 units in a room that names none, or names one of
560 or less), up to 18%
quieter behind the camera, and panned to the side it is on. Returns the voice; `-1` as
`sound_play`; `-2` off the field (there is no camera). The place is taken once, when the
sound starts: the voice does not follow the camera or anything else afterwards, unless
the mod moves it or has it follow something (`sound_move`, `sound_follow`, 1.14). A sound
out of range still returns a voice (it plays at no volume). SDK: `sound.play_at(gain,
pitch, at) -> Option<Voice>`.

### `sound_move(voice, gain: f32, x, y, z: f32) -> i32` — 1.14
Places a playing voice at another place of the room: its volume and side are worked out
again by `sound_play_at`'s rule, with `gain` (0 to 4) as its full volume. For a sound on
something the mod itself moves (a model or a mesh it draws): call it each tick with the
thing's place. It ends a `sound_follow` of the voice. 0; `-1` a voice that is not one
(0 or less) or a number that is not finite; `-2` off the field. A voice that has ended is
not an error: nothing is heard. SDK: `voice.move_to(gain, at)`.

### `sound_follow(voice, gain: f32, kind, id) -> i32` — 1.14
The voice follows something from now on: the game places it again every field tick, as
`sound_move` would. `kind` 1 Sora (`id` unused), 2 an enemy by its id (as `enemy_get`
gives it), 3 a party member by its index in `party_member`'s list; `kind` 0 ends the
following and leaves the voice where it is heard now. When the thing is gone (the enemy
defeated or out of the room, the member out of the party, the field left) the following
ends and the voice plays on where it last was: stop it yourself if it should end
(`sound_stop`, which also ends the following). 0; `-1` a bad voice, kind or gain; `-2`
off the field; `-4` nothing with that id this tick (and any following of that voice has
ended). A mod has at most 32 voices following: a 33rd takes the oldest one's place.
`pitch` stays as the voice was started. SDK: `voice.follow(gain, Follow::Enemy(id))`
(`Follow::Sora`, `Follow::Member(index)`), `voice.unfollow()`.

### `sound_stop(voice)`
SDK: `voice.stop()`.

### `stream_push(ptr, frames) -> i32`
Adds stereo frames (2 f32 each, −1..1, 48 kHz) to the mod's stream; returns how many fit.
The buffer holds one second; push about 800 frames a tick (48,000 / 60) to keep it
playing. The streams of every code mod are mixed over the game's sound on the effects
volume, while no cutscene holds the game's stream. SDK: `sound::stream_push(&frames)`.

### `stream_queued() -> i32`
Frames waiting. SDK: `sound::stream_queued()`.

### `sound_game(name_ptr, name_len, gain, pitch, pan: f32) -> i32` — 1.3
Plays one of the game's own sounds by name; returns its voice (for `sound_stop`), `-4`
for a name the game does not have, `-1` a value not finite. `gain`, `pitch` and `pan`
as `sound_play`. The names (the system sounds the field and its menus play):

| Name | Sound |
| --- | --- |
| `cursor` | a menu cursor moves |
| `decide` | a choice is made |
| `menu_open`, `menu_close` | a field submenu opens / closes |
| `cannot` | something cannot be done |
| `lock_on`, `lock_off` | the manual lock-on engages / is released |
| `low_hp` | the low-HP alarm |
| `window` | a treasure / information window opens |
| `camp_open` | the camp menu opens |
| `deck_swap` | the command deck changes |
| `chest_open` | a chest opens |
| `tutorial_page` | a tutorial page turns |
| `save_point` | the save point's hum (it loops: stop its voice) |
| `info_bar` | the information bar appears |
| `item_used` | an item is used |
| `timer_beep` | 1.9: a countdown's beep |
| `minigame_end` | 1.9: a game ends with no winner (a draw) |
| `game_over` | 1.9: a game is lost |
| `cup_won` | 1.9: a cup is won |
| `cup_start`, `cup_round` | 1.9: a cup match starts / a new round starts (the cups' bank, read once a duel is on: silent before) |

Names are only ever added; a later version may add more. SDK:
`sound::play_game("decide", 1., 1., 0.) -> Option<Voice>`.

### `sound_game_name(index, out, cap) -> i32` — 1.3
The name at `index` (0, 1, ...) of that list, written to `out` (at most `cap` bytes);
its full length, or `-4` past the end. SDK: `sound::game_names()`.

### `sound_game_id(id, gain, pitch, pan) -> i32` — 1.12
Plays one of the game's sounds by its id, bank × 1000 + sound, from the sound banks the
field has loaded (the system bank se000 is bank 0, se999 bank 999; the field's other banks
are numbered as it loads them). `gain`, `pitch` and `pan` as `sound_play`. Returns its voice
(`sound_stop` stops it); a sound the banks lack plays nothing. `-1` an id past 999 999 or a
number that is not finite.

### `sound_voice(kind, line, gain, pitch, pan) -> i32` — 1.12
Plays one of Sora's own battle voice lines, as his motions call them: 00battle's `vtbl` row
of kind `kind` for him (8 is his Drive and summon call, 3 his item use, 4 to 7 his attack and
recovery shouts, 29 and 30 his hurt cries) and `line` 0 to 4, the row's sounds in order, from
the voice bank the field has loaded for the world. A mod that plays a line in several games
picks the same `line` in each so all hear the same one. Returns its voice; `-4` where the
row has no such line, `-2` while no field has loaded his voices, `-1` a bad kind or line.

SDK: `sound::play_id(id, gain, pitch, pan) -> Option<Voice>`,
`sound::voice(kind, line, gain, pitch, pan) -> Option<Voice>` (1.12).

The game's other sounds (a Keyblade's hits, a world's sounds) have no names: `sound_game_id`
plays them by number, from the banks the field has loaded.

### Music — 1.14

A mod has one music voice of its own, apart from its 32 sound voices. It plays on the game's music volume (the Music setting) and goes round a clip's loop points. It can be started on any screen, but it does not carry over between the field and the screens outside it (the title screen, the world map), which have their own sound output: start it again after `screen()` changes between them.

It ends when the mod is turned off, reloaded or trapped, and when the mods stop. The game keeps a whole clip decoded in memory, as it does its own music (it does not read music from the disk as it plays), so a long track counts against the mod's 32 MiB of samples: a 3 minute stereo track at 44,100 Hz is about 30 MiB. Use mono or 22,050 Hz for long music.

### `music_play(sound, gain: f32, fade) -> i32` — 1.14
Plays clip `sound` (from `sound_create`, `sound_load` or `sound_asset`; give it loop points
there for music that goes round) as the mod's music, in place of what the mod's music
voice played, faded in over `fade` ticks (0..600). `gain` 0..4. 0; `-1` a clip the mod has
not made, a gain that is not finite or a fade out of range.

### `music_play_game(track, gain: f32, fade) -> i32` — 1.14
Plays one of the game's own music tracks as the mod's music: `track` is the number in the
name of the game's `bgm/music<NNN>` file (0..999), read from the player's install while
the game runs, with the track's own loop. It starts a moment later (the track is read and
decoded on a worker thread, about a second), at the game's level for the track times
`gain`. 0 once asked; a number the game has no track for plays nothing and the log says
so. `-1` a track, gain or fade out of range; `-2` while no field runs (the game's files
are read there). The game has no table of names for its tracks.

### `music_stop(fade) -> i32` — 1.14
Fades the mod's music out over `fade` ticks (0..600) and ends it. 0; `-1` a fade out of
range.

### `music_pause(on: i32)` — 1.14
Stops the mod's music where it is (1) or lets it go on from there (0).

### `game_music_hold(hold: i32, fade) -> i32` — 1.14
Holds the field's own music silent (`hold` 1: its field track and its battle track fade
out over `fade` ticks and wait where they were, and the game's switching between them
stands still) or gives it back (`hold` 0: the track of the state the game is in fades in
from where it waited). It is held until the mod gives it back, and the game gives it back
itself when the mod is turned off, reloaded or trapped, and when the mods stop. While one
mod holds it, it stays held. It is the field's music only: a cutscene's, a menu's and the
title screen's music are not held, and a room entered while it is held starts its own
music when the hold ends. 0; `-1` a fade outside 0..600.

SDK: `sound::music::play(sound, gain, fade)`, `music::play_game(track, gain, fade)`,
`music::stop(fade)`, `music::pause(on)`, `music::hold_game(hold, fade)`.

---

### `volume_get(which) -> i32` — 1.19
The player's volume settings, each 0 to 10: `which` 0 master, 1 music, 2 sound effects,
3 voices. The game already applies them to everything a mod plays; this is for a mod that
shows them or mixes its own stream by them. `-1` past 3; `-2` for a moment at the start,
before the settings are read. SDK: `sound::volumes() -> Option<Volumes>`.

### `sound_playing(voice) -> i32` — 1.19
1 while a voice the mod started (`sound_play`, `sound_game`, `sound_voice` and the rest)
still sounds, 0 once it has ended or was stopped, and for a number that is no voice of
the mod's. A voice counts as sounding from the call that started it. SDK:
`voice.playing() -> bool`.

### `sound_voice_of(member, kind, line, gain, pitch, pan) -> i32` — 1.19
`sound_voice` for the party: `member` 0 is Sora (the same as `sound_voice`), 1 to 3 the
party member in that place of `party_get`. `kind` and `line` as in `sound_voice`, from
the member's own voice rows and the bank the field has loaded for them. Returns its
voice; `-1` a bad member, kind or line; `-2` with no party, or a member whose voices the
field has not loaded (a guest in some rooms); `-4` no member in that place, or no such
line in the row. SDK: `sound::voice_of(sound::Speaker::Member(0), kind, line, gain,
pitch, pan) -> Option<Voice>` (the SDK counts members from 0, as `party::get` does).

### `music_stream(path_ptr, len, gain: f32, fade, looped) -> i32` — 1.19
Plays an Ogg Vorbis file of the mod's `assets/` folder as the mod's music, **decoded as
it plays** instead of whole in memory: a long track costs its file's size (at most
64 MiB) and not the 32 MiB of samples `music_play` counts. It takes the place of the
mod's other music, fades in over `fade` ticks (0 to 600), and with `looped` 1 starts
again from its beginning when it ends. `music_stop`, `music_pause` and a later
`music_play` act on it as on the mod's other music, and like it, it does not carry over
between the field and the screens outside it. Mono or stereo, 8,000 to 96,000 Hz. 0;
`-1` a bad path, gain or fade; `-4` no such file; `-5` not an Ogg Vorbis file the game
can decode (the log says why). SDK: `sound::music::stream(path, gain, fade, looped)`.

## World (`world`)

### `area_id() -> i32`
`world << 8 | area`, or `-2` before the field. SDK: `world::area() -> Option<(u8, u8)>`.

### `area_name(out, cap) -> i32`
The area's short name, e.g. `tt07` (world letters and two digits). SDK:
`world::area_name()`.

### `world_find(name_ptr, len) -> i32` — 1.8
A world's number, as `travel` takes it and `area_id` gives it: for one of the game's own
worlds by its two-letter file code (`"tt"` is 2, `"hb"` 4, `"he"` 6: `zz es tt di hb bb he
al mu po lk lm dc wi nm wm ca tr eh` are 0 to 18), for a made world by its
`create/worlds/<id>.json` id or its own code. **`-2`** (not `-4`) when no world has that
name. Made worlds are numbered from 19 up as the game reads the mods, so a made world's
number can change between runs: look it up rather than keep it. The name is read up to 64
bytes; text that is not UTF-8 traps. SDK: `world::find(id) -> Option<u8>`.

### `collision_count() -> i32`
Triangles in the area's collision (walls and floors; in field coordinates). Ready from
the area's first tick.

### `collision_triangles(out, first, count) -> i32`
9 f32 each (three corners). How many written. SDK: `world::triangles()`.

### `raycast(from x, y, z, to x, y, z, out) -> i32`
The first collision triangle on the segment; 1 and 7 f32 at `out` (hit point x, y, z;
normal x, y, z facing back along the ray; t 0..1 along the segment), or 0.
SDK: `world::raycast(from, to) -> Option<Hit>`. Cost: the triangles in the 2 m cells the
segment's box covers; keep rays short where you can.

### The room's people, chests and prizes — 1.14

Read only, as the room has them this tick. All of them answer `-2` where there is no
area of the game (before the field, on the world map, in the test room's arena, which
keeps no such lists). The lists are the room's as the story has it now: a person the
story has not placed is not listed.

### `npc_count() -> i32`, `npc_state(index, out) -> i32`, `npc_name(index, out, cap) -> i32` — 1.14
The people the room places (townspeople, shopkeepers, story characters standing in the
field; not enemies, not the party). `npc_state` writes 28 bytes: the object's number in
the game's object list (`i32`), its talk number (`i32`, 0 for none; kind-24 events carry
it), flags (`i32`: bit 0 it is in the room now, bit 1 Sora can talk to it), then `f32` x,
y, z and yaw. 1, or 0 past the last. `npc_name` writes the object's name as the game's
files have it (e.g. `N_EX690_TT_WOMAN_A_RTN`, up to `cap` bytes) and returns its length;
`-4` past the last. SDK: `world::npcs() -> Option<Vec<Npc>>` (`name`, `object`, `talk`,
`here`, `talks`, `position`, `yaw`).

### `chest_count() -> i32`, `chest_state(index, out) -> i32` — 1.14
The room's treasure chests. 28 bytes: the chest's object number (`i32`), the item it
holds (`i32`, the game's item number, 0 when the game lists none), its state (`i32`: 0
closed, 1 opening, 2 opened; a chest opened in an earlier visit reads 2), then `f32` x, y,
z and yaw. 1, or 0 past the last. Kind-21 events say when Sora opens one. SDK:
`world::chests() -> Option<Vec<Chest>>` (`object`, `item: Option<u16>`, `state:
ChestState`, `position`, `yaw`).

### `prize_count() -> i32`, `prize_state(index, out) -> i32` — 1.14
The prizes lying in the room: orbs not yet flying into the one who gathers them, and
item boxes. 20 bytes: the kind (`i32`), the item (`i32`, for kind 100, else 0), then
`f32` x, y, z. The kinds: 0 small HP, 1 big HP, 2 big munny, 3 medium munny, 4 small
munny, 5 small MP, 6 big MP, 7 small Drive, 8 big Drive, 100 an item's box. 1, or 0 past
the last. The order changes as prizes are taken: read the whole list each tick you need
it. SDK: `world::prizes() -> Option<Vec<Prize>>` (`kind: PrizeKind`, `position`).

### `chest_bit(index) -> i32` — 1.17
The bit a chest has among the save's opened chests, for the chest at `index` of
`chest_state`'s list: what `chest_opened` and `chest_opened_set` (Save) take. 0 for a
chest the game keeps no bit for, `-1` past the last, `-2` off the field. SDK:
`world::chest_bits() -> Vec<u16>`, in `world::chests()`' order.

A person or a chest can be hidden for the visit (`npc_hide`, `chest_hide`, Room, 1.18).
Placing one, or taking one out for good, is not offered: the room's script, the story's
flags and the save's chest bits each hold a part of them, and no one call keeps the three
in step. A mod makes a person or a chest of its own from parts it already has (a model, a
Triangle prompt, a talk window or an item, and its own save data; the cookbook has the
recipe). Prize orbs can be dropped (`prize_drop`, Spawn).

### `exit_count() -> i32`, `exit_state(index, out) -> i32` — 1.18
The room's exits: the points of its setup that take Sora to another room when he walks
into their zone. `exit_count` says how many (0 in a room with none, `-2` off the field).
`exit_state` writes 52 bytes at `out`:

| Offset | Field |
| --- | --- |
| 0 | the point's id in the room's setup (`i32`) |
| 4, 8, 12 | where it leads: world, area, and the entrance Sora arrives at (3 × `i32`) |
| 16 | flags (`i32`): 1 its point is on in the room now and it has not been taken, 2 the story keeps it shut, 4 a mod keeps it shut (`exit_block`) |
| 20 | its zone's shape (`i32`): 0 a box, 1 a cylinder, 2 the whole room |
| 24 | the zone's centre, x y z (3 × `f32`, field units) |
| 36 | the zone's half sizes (3 × `f32`; a cylinder's radius is in x and z) |
| 48 | the zone's turn about the up axis (`f32`, as a model's yaw) |

1, or 0 past the last. A room's setup lists the exits of every state of the story: one
whose point is not on now reads flag 1 clear, and its zone is what its record would make.
Half sizes of 0 mean the record gives it no zone. The list's order does not change during
a visit. Kind-39 events say when Sora goes through one. SDK: `world::exits() ->
Option<Vec<Exit>>` (`point`, `world`, `area`, `entrance`, `open`, `story_shut`,
`mod_shut`, `shape: ExitShape`, `centre`, `half`, `yaw`).

### `room_fog_get(out) -> i32` — 1.18
The room's own fog as its files give it, whatever a mod has changed: 8 × `f32` at `out`,
1 when the room has fog (0: it has none, and the rest are 0), the colour's red, green and
blue (0 to 255), where the fog starts and where it is full (field units from the camera),
and the least and the most of it (0 to 255). 1; `-2` before a room is drawn (and in the
bare test arena). SDK: `world::room_fog() -> Result<Option<Fog>, ()>` (`colour`, `near`,
`far`, `min`, `max`).

### `room_light_get(index, out) -> i32` — 1.18
One of the room's sixteen colours that light its characters (the map's floor says which
row lights a character where it stands): 4 bytes at `out`, red, green, blue and a fourth
byte as the room's file has them, 128 being 1. The room's own, whatever a mod has
changed. 1; `-1` a row outside 0 to 15; `-2` before a room is drawn. SDK:
`world::room_lights() -> Option<[[u8; 4]; 16]>`.

### The room's mission — 1.17
A mission is the script a room runs for a fight or a minigame with a goal: it counts,
keeps a timer, draws its gauges and ends cleared or failed. The room's setup starts its
own; a mod can read whichever runs, and start one in a room that has none
(`mission_start`, Session).

### `mission_state(out, cap) -> i32` — 1.17
Writes up to `cap` (at most 10) × `i32` at `out` and returns how many: 0 the state (0 no
mission, 1 running, 2 cleared, 3 failed), 1 its number in the room's setup (0 for one a
mod started), 2 the timer's readout in frames, 60 a second (−1: no timer on the screen),
3 whether the timer counts down (1) or up (0), 4 to 6 the mission's three counts (−1: it
has not got that one), 7 the combo counter (−1: none), 8 the stopwatch in frames (−1:
none), 9 the end's code once it is cleared (0 before). What a count counts is the
mission's own business (enemies left, orbs gathered, hits taken): read a mission you know.
`-2` off the field. A cleared or failed mission stays readable until the room changes.
SDK: `world::mission() -> Option<Mission>` (`state: MissionState`, `id`, `name`, `timer:
Option<(i32, bool)>`, `counts: [Option<i32>; 3]`, `combo`, `watch`, `end`); `None` with
no mission.

### `mission_name(out, cap) -> i32` — 1.17
The mission's file name (`"HB02_KINOKO_ROX"`, `"TT14_MS109"`) as up to `cap` bytes at
`out`; returns its whole length, 0 with no mission. It is the name `mission_start` takes.

### The shops — 1.17
### `shop_count() -> i32`, `shop_signal(index) -> i32`, `shop_goods(signal, out, cap) -> i32` — 1.17
The game's shops, from its shop table: `shop_count` says how many (0 until the camp
menu's files are read, which a room of a world has done by its first second),
`shop_signal(index)` gives a shop's number (the signal its shopkeeper's talk sends; `-1`
past the last), and `shop_goods` writes up to `cap` × `i32`, the item numbers the shop
would sell if it were opened now, in its list's order, and returns how many there are
(`-4`: no such shop). The goods follow the story (a shop gains rows as flags are set, and
a town's shop also sells what the visited worlds' shops do) and every mod's `shop_stock`
changes. Prices are the item table's and are not read here. SDK: `world::shops() ->
Vec<i16>`, `world::shop_goods(shop) -> Option<Vec<u16>>`.

---

## Enemies (`enemies`)

Read-only. To damage them, see Attack (`attack`); to bring more in, or to change one's HP
or place (1.13), Spawn (`spawn`).

### `enemy_count() -> i32`
How many the room has (0 off the field). The list is this tick's: an index is not an id.

### `enemy_get(index, out) -> i32`
32 bytes: id u32 (the same while the enemy lives in this area), alive i32, hp i32, max
HP i32 (−1 when the game keeps none for it), position 3 × f32, yaw f32. 1, or 0 for an
index past the end.

### `enemy_name(index, out, cap) -> i32`
Its object's name in the game's table; its length, `-4` for an index past the end (where
`enemy_get` gives 0). SDK: `enemies::all() -> Vec<Enemy>`.

### `enemy_state(index, out) -> i32` — 1.13
What the enemy at `index` (as `enemy_get`'s) is doing: 4 × `i32` at `out`.

| Offset | Field |
| --- | --- |
| 0 | the motion slot it plays |
| 4 | the running act's place in its script's act table, −1 for an enemy with no script (the test room's own Shadow) |
| 8 | ticks into the motion |
| 12 | flags: 1 the lock-on can take it, 2 a code mod brought it in (`enemy_spawn`) |

1, or 0 for an index past the end. The numbers are the game's own for that kind of enemy:
motion 3 of one kind is not motion 3 of another, and the game has no names for them. Watch
an enemy in the log to learn its numbers. From 1.18 flag 4 says a mod holds it frozen
(`enemy_freeze`), and `enemy_act_name` gives the acts their names. SDK:
`enemies::state(index) -> Option<State>` (`motion`, `act`, `elapsed`, `targetable`,
`brought`, `frozen`).

### `enemy_act_count(id) -> i32`, `enemy_act_name(id, index, out, cap) -> i32` — 1.18
An enemy's acts, by its **id** (as `enemy_get` gives it): the routines of its AI script
(`"idle"`, `"move_target"`, `"atk_kick"`, `"dead"`), in the order of its script's act
table, which is the number `enemy_state` gives for the running act and the number
`enemy_act` (Spawn) takes. `enemy_act_count` says how many: 0 for an enemy with no script
(the test room's own Shadow, and a few hand-made stand-ins), and for a script's enemy in
its first tick, before the script has made its table; `-4` when no living enemy has that
id. `enemy_act_name` writes up to `cap` bytes of a name at `out` and returns its whole
length; `-1` past the last act. The names are the script's own: one kind of enemy's are
not another's. SDK: `enemies::acts(id) -> Vec<String>`.

### `lock_target(out) -> i32` — 1.13
What the lock-on is on: 3 × `i32` at `out`, the target's id (an enemy's, as `enemy_get`
gives it; another player's slot when the third number is 1), 1 when the player holds the
lock (0 when the game picked the target itself, as it does for the nearest enemy), and 0
an enemy or 1 another player's Sora (in a duel). 1, or 0 with no target (and off the
field). Event 18 comes when it changes. SDK: `enemies::lock_target() ->
Option<LockTarget>` (`id`, `held`, `player`).

---

## The mod's own files (`assets/`, no permission) — 1.13

A mod keeps the new files it brings (pictures, sounds, models, fonts, data) in an
`assets` folder at the top of the mod, beside `mod.json`, in subfolders by kind:

```
my-mod.kh2mod
  mod.json
  mod.wasm
  logo.png
  assets/
    images/     pictures (.png, .dds)
    sounds/     sounds and music (.wav, .ogg)
    models/     models (.glb, .gltf; the game's .mdlx with its .mset) - 1.14
    fonts/      fonts (.ttf, .otf) - 1.14
    data/       anything else the mod reads (text, tables, levels)
  files/        replacements of the game's own files
  create/       recipes for made content
```

The subfolders are a habit the kit, the templates and `mod_compat_check` follow; the game
reads any file under `assets/`, however deep (16 folders), whatever its name. A file named
`README` (`README`, `README.md`, `readme.txt`; not `readme_art.png`) is a note and is left
out, as is a file or folder whose name starts with a dot.

The functions take a path **from below `assets/`**, with `/` between its parts:
`images/icon.png` names `assets/images/icon.png`. `\` is read as `/`, and the letters'
case does not have to match (a path that matches exactly wins). The game only looks the
path up among the files it listed in the mod's own `assets/` folder as it read the mod, so
nothing else can be named: an empty path, one over 260 bytes, one with a `:`, one that
starts with `/`, and one with a `.` or `..` part are all `-1`.

They are read-only and need no permission and no `"needs"` entry: they are bytes the mod
brought, the same as bytes compiled into its module. They work on every screen, from
`kh2_init` on. A mod kept as a folder is read from the folder, a `.kh2mod` from inside the
ZIP. Shift+R starts the mod again when one of its assets changed.

Why use them instead of `include_bytes!`: the module stays small and quick to compile, a
picture or sound can be swapped without building, and `texture_asset` and `sound_asset`
decode the file in the game without a copy through the mod's memory.

What the game makes of each kind, and what one mod may have of it:

| Kind | Function | Limits |
| --- | --- | --- |
| Picture | `texture_asset` (`hud`) | 64 textures, 2048 a side |
| Sound, music | `sound_asset`, then `sound_play` or `music_play` (`sound`) | 64 clips, 32 MiB of samples |
| Model (1.14) | `model_asset` (`models`) | 8 models, 16 MiB a file, a glTF 200,000 triangles |
| Font (1.14) | `font_asset` (`hud`) | 4 fonts, 8 MiB a file |
| Anything | `asset_read` | the mod's own memory |

These live in the game's memory, not the mod's: they do not count against `memory_mb`,
which is why each has a fixed limit of its own.

### `asset_count() -> i32`
How many files the mod has under `assets/`. SDK: `assets::count()`.

### `asset_name(index, out, cap) -> i32`
The path of file `index` (0 to count − 1) from below `assets/`, written as text; returns
its full length. `-2` past the end. The order is the order the mod holds them in (by name
in a folder, the archive's own order in a `.kh2mod`). SDK: `assets::name(index)`,
`assets::list()`.

### `asset_size(path_ptr, len) -> i64`
The file's size in bytes. `-4` a file the mod does not have, `-1` a path that is not a
plain one, `-5` when the size cannot be told. SDK: `assets::size(path) -> Result<u64, Error>`.

### `asset_read(path_ptr, len, offset: i64, out, out_len) -> i32`
Reads up to `out_len` bytes (64 MiB at most a call) from `offset`; how many were read (0 at
the end). `-4` and `-1` as `asset_size`, also `-1` for a negative offset or more than
64 MiB asked; `-3` for a file over 64 MiB or over the mod's memory limit; `-5` when it
cannot be read. A file inside a `.kh2mod` is unpacked whole on the first call and kept
until its end has been read, so read a file from start to end rather than a little of
many. The read that finds the end (an `offset` at or past the size) is answered without the
file. The bytes land in the mod's own memory: a file that leaves no room there turns the
mod off, as any allocation past `limits.memory_mb` does. SDK: `assets::read(path) -> Result<Vec<u8>, Error>`, `assets::text(path)`,
`assets::read_at(path, offset, &mut buf)`.

---

## Needs (`needs`)

Files and folders of the player's own that the mod's `"needs"` ask for, read-only. The mod
never learns the path. Name a need by its id; for a folder need, a file inside it as
`"<id>/<path>"` (plain parts only).

How the game gets each one:

1. **Found.** A need with a `"find"` block (a Steam app and a path inside its install, see
   [code-mods-design.md](code-mods-design.md)) is looked for by the game as it starts:
   the game's own folder first when the app is the collection's, then that app in every
   Steam library. What it finds is kept as the choice, with no question.
2. **Asked as the game starts.** For each need of an enabled mod still not answered, the
   launcher asks once before the code mods start: Locate (a file browser) or Skip. A
   skipped need is not asked again; the launcher's Settings (hold Shift as the game
   starts) changes any of them later.
3. **Asked from the title row.** When the row of a mod with a `"title_entry"` is chosen
   and one of its needs has nothing usable, the game looks again (step 1) and then, where
   the system has a file picker (Windows), opens it for the first one still missing (once
   more if the choice is not what the need asks for). What is found or chosen reaches the
   running mod at once, so read the need again after event 12. Closing the picker gives
   the title back with no event.

A mod turned on in the Mods screen while the game runs is asked for its files at the next
start. A chosen file that is gone, and that the game does not find again by itself, is
forgotten: the game asks for it again.

### `need_size(id_ptr, id_len) -> i64`
Its size; `-4` until it is chosen (or when the file is not there), `-1` for an unknown id,
a folder need named without a file inside it or a file need named with one.

### `need_read(id_ptr, id_len, offset: i64, out, out_len) -> i32`
Reads up to `out_len` bytes (64 MiB at most a call) from `offset`; how many were read (0 at
the end). `-4` and `-1` as `need_size`, also `-1` for a negative offset or more than 64 MiB
asked, `-5` when the read failed.
SDK: `needs::size(id)`, `needs::read(id, offset, &mut buf)`, `needs::File::open(id)`
(`std::io::Read + Seek`).

---

## Cache (`cache`)

The mod's own folder, `<data folder>/mod-cache/<mod>`, kept between sessions, within
`limits.cache_mb` (default 512 MiB). Names are relative paths of letters, digits, `-`,
`_` and `.`, up to 16 parts and 240 characters, no part starting with `.`.

| Function | Does |
| --- | --- |
| `cache_size(name_ptr, len) -> i64` | its size, or `-4` |
| `cache_read(name_ptr, len, offset: i64, out, out_len) -> i32` | bytes read (64 MiB a call at most) |
| `cache_write(name_ptr, len, data, data_len, append) -> i32` | writes (append 0) or adds to (1) the file; folders are made; `-3` past the cap |
| `cache_delete(name_ptr, len) -> i32` | a file, or a folder and all in it |
| `cache_used() -> i64`, `cache_limit() -> i64` | bytes |

SDK: `cache::read(name)`, `read_at`, `write(name, &bytes)`, `append`, `delete`, `size`,
`used`, `limit`.

**Made files** (1.8). A code mod can make game files the way a plain mod ships them:
whatever it writes under `made/create/` and `made/files/` in its cache is read as if it
were in the mod's own `create/` and `files/` folders (a file the mod itself has wins). The
game reads mods as it starts, so files made during `kh2_init` are seen from the next start;
a made world (`made/create/worlds/<id>.json`) is on the world map from then on. This is how
a mod builds content from the player's own install (`needs`) without shipping any of it.

### The mod's own data in the save — 1.15

Up to 64 KiB of the mod's own bytes that **belong to the game being played**, not to the
PC: they are written with the player's save when the save screen writes a slot, come back
when that slot is loaded, and are empty in a new game. Use it for what the mod must
remember about this playthrough (a quest's state, what was unlocked, a counter); what
belongs to the player whatever the save (a high score list, downloaded files) goes in the
cache folder above.

The bytes are one block, read and replaced as a whole. They are held in memory while the
game runs: a write is in the next save the player makes and is lost with the game when the
player quits without saving, exactly as the game's own progress is. The game keeps them in
a file of its own beside the save slots, never inside the slot files (which stay the
original game's format), so a slot copied by hand to another PC arrives without them.

| Function | Does |
| --- | --- |
| `save_data_size() -> i32` | how many bytes the mod has in the game being played (0 for none) |
| `save_data_read(offset, out, cap) -> i32` | copies up to `cap` bytes from `offset` to `out`; returns how many (0 past the end); `-1` a negative offset or cap |
| `save_data_write(ptr, len) -> i32` | replaces the block with these bytes (`len` 0 empties it); 0, `-1` a negative length, `-3` more than 65,536 bytes (nothing is changed) |

Event 29 says a save was loaded (read the block again then) and event 30 that a new game
began (the block is empty). The functions answer on every screen.

SDK: `save_data::read() -> Vec<u8>`, `save_data::write(&bytes) -> Result<(), Error>`,
`save_data::size()`, `save_data::LIMIT`; `Event::SaveLoaded`, `Event::NewGame`.

---

## Attack (`attack`) — 1.1

Attack volumes of the mod's own that strike the room's enemies as Sora's attacks do:
his strength and abilities, the ATKP row's damage, element and reaction, the hit spark,
the hit sounds, and a `HIT_DEALT` event (`ENEMY_DEFEATED` when it finishes one). The
hit comes from Sora's own body (not the Keyblade). Hits land only while the field runs;
in a menu, a load or a cutscene the volumes are ignored.

### `attack_sphere(key: i32, atkp: i32, x, y, z, radius, height: f32) -> i32` — 1.1
Puts one volume in the field for **this tick only**: a sphere of `radius` at `x, y, z`
(field units, the space of `player_position` and `enemy_get`), or with `height` > 0 an
upright cylinder of that radius and height around the point, as the game's body attack
shapes. `atkp` is the ATKP row (1..65535); **0 is the default, row 126** (the
Keyblade's first ground combo hit: moderate damage, a normal flinch). Rows the game
lacks strike nothing. Use rows of Sora's side; an enemy's row behaves as that row says.

`key` is the mod's own number for the attack. The same key on consecutive ticks is one
attack, which strikes each enemy **once**, as one Keyblade swing does; call it every
tick the attack is out. Leave the key out for a tick (or use another key) and the
attack is over: the next one can strike the same enemy again. Several volumes with one
key in a tick are one attack (each enemy is struck once by any of them).

0, or `-1` (a row past 65535, a centre not finite, a radius not in 0 < r ≤ 5000, a
height not in 0..5000), `-3` past 16 volumes this tick.

SDK: `attack::sphere(key, atkp, centre, radius)`, `attack::cylinder(key, atkp, centre,
radius, height)`, `attack::DEFAULT` (0).

### `enemy_attack_sphere(key, atkp, x, y, z, radius, height: f32, power) -> i32` — 1.15
The other side's counterpart of `attack_sphere`: a volume that strikes **Sora and the
party members in the field** as an enemy's attack does. The game's own code lands it: the
ATKP row's damage, element and reaction (a flinch, a blow away, a launch), Sora's guard
and his invulnerable moments (a dodge roll, a hurt motion already playing), the hit spark
and sounds, and a kind-7 event with who struck = −32 (`Who::Mod`) and, for Sora, kind 2.
An attack Sora guards is a guard (kind 7 with w = 1) and does no damage.

The volume is in the field for **this tick only**, shaped as `attack_sphere`'s (a sphere,
or with `height` > 0 an upright cylinder). The same `key` on consecutive ticks is one
attack, which strikes Sora once and each member once; leave the key out for a tick and the
next one can strike again.

`atkp` is the ATKP row (1..65535). **0 is the default: a Shadow's claw swipe** (the first
attack row of the enemy the game keeps for its battle tables). Use rows of the enemies'
side; rows the game lacks strike nothing. `power` is the attacker's strength the row's
damage is worked out from, 1 to 999; **0 takes that Shadow's own strength**.

The room needs the battle's tables: every room the game itself starts has them; a room
started without them and the screens off the field do not (`-2`).

0; `-1` a row past 65535, a power not in 0..999, a centre not finite, a radius not in
0 < r ≤ 5000 or a height not in 0..5000; `-2` this room has no battle; `-3` past 16
volumes this tick.

SDK: `attack::enemy_sphere(key, atkp, centre, radius, power)`, `attack::enemy_cylinder(key,
atkp, centre, radius, height, power)`, `attack::ENEMY_DEFAULT` (0).

### `damage_scale(side, percent) -> i32` — 1.16
Every hit on one side does `percent` of its damage, 0 to 1000: `side` 0 what **Sora**
takes, 1 what the **party members** take, 2 what the **enemies** take (from Sora, the
party and the mods' own volumes alike). The game works the hit out as always (strength,
defence, the attack's row, the difficulty, the debug menu's own rates) and the percent
is applied last, to the nearest whole number (rounded down before 1.21), and a hit that did
something still does 1: only at 0 does the hit land, with its reaction, spark and events,
and take no HP. **It holds until the mod changes it or stops** (100 lets it
go); several mods' percents multiply. The numbers a hit's events carry are after the
percent. Not scaled: damage a mod sets itself (`enemy_set_hp`, `player_set_hp`), the
duel's own hits (`duel_hits`), and the bare test arena's own Soldier, which does not
use the battle's tables. 0; `-1` another side or percent.

### `player_invulnerable(ticks) -> i32` — 1.16
No hit reaches Sora for `ticks` field ticks, 1 to 600: attacks pass through him as in
the game's own moments after a knock-down (no damage, no reaction, no guard). A longer
time already running, the game's or another mod's, is kept. 0; `-1` out of range; `-2`
while the field does not run or with no Sora.

### `enemy_invulnerable(id, ticks) -> i32` — 1.16
No attack volume reaches enemy `id` (as `enemy_get` gives it) for `ticks` field ticks, 1
to 600: Sora's Keyblade, magic, the party's attacks and the mods' own volumes pass
through it. Asked again, the longer time holds. Its own attacks go on. 0; `-1` out of
range; `-2` while the field does not run; `-3` past 16 asks a tick; `-4` no such enemy.
The bare test arena's own Shadow (no battle tables) is not covered.

SDK: `attack::damage_scale(Side::Sora | Side::Party | Side::Enemies, percent)`,
`attack::player_invulnerable(ticks)`, `attack::enemy_invulnerable(id, ticks)`.

To **change or cancel one hit**: there is no call that stops a single hit in flight
(see Not in v1); a mod sets the rate before the hit can land (0 for a time in which
nothing harms, another percent for a shield or a curse) or keeps one fighter from harm
for the ticks it chooses, and puts HP back with `player_set_hp` on the hit's event when
it wants to undo one after the fact.

---

## Models (`models`) — 1.1

The game's own models, `obj/<name>.mdlx` of the player's installed game (no model
files from the mod), drawn in the field in their bind pose. Names are 1 to 32 of
`A-Z a-z 0-9 _`, without `.mdlx`; e.g. `F_TT010`, Twilight Town's skateboard.

Reading is rationed. Models and motions are read on worker threads the first time they are
asked for. In one tick `model_bounds` starts at most 4 new model reads for a mod, and the
motion functions (`model_motion_length`, `model_motion_ticks`, `model_motion_bones`) at most
4 new motion reads: a fifth new name that tick answers 0 ("being read") without starting
its read, so ask again the next tick. One mod draws at most 4 models a tick (`model_show`,
`model_play` and `model_pose` together; each draw starts its own model's read). All mods
together have 64 model names and 64 motions in a session; one asked for past that is never
read (it keeps answering 0, and draws nothing).

### `model_show(name_ptr, name_len, matrix_ptr) -> i32` — 1.1
Draws the model **this tick** with the 16-`f32` column-major transform at `matrix_ptr`
(world space, the space of `player_position`; rotation, translation and scale).
A tick that does not call it hides it. The first call for a name reads the model on a
worker thread; it shows up a few frames later. Twice the same name is two copies.
0, `-1` (a bad name, a matrix not finite), `-3` past 4 models this tick. A name the
game does not have draws nothing (the log says so).

### `model_bounds(name_ptr, name_len, out) -> i32` — 1.1
The model's bounds in its own space (as drawn with the identity transform): writes
min x, y, z, max x, y, z (6 × `f32`) and returns 1. 0 while it is being read (asking
starts the read; ask again a later tick), `-4` when the game has no such model,
`-1` a bad name.

### `model_play(name_ptr, name_len, matrix_ptr, motion, time: f32, flags) -> i32` — 1.3
Draws the model this tick as `model_show` does, posed in one of its own motions:
`motion` is the slot in the model's `obj/<name>.mset` (0 is usually its idle), `time` how
far in, in ticks (60 a second). `flags` 1 loops it (past its end it goes round from the
motion's own loop frame; without 1 it holds its last frame), 2 lights it by the area's
light under it, as the game's characters are lit. The model's own root move is taken
out: it stays where the matrix puts it. The first use of a motion reads it on a worker
thread; until then (and for a motion the model does not have, which the log names) the
model stands in its bind pose. Posing needs the GPU skinning path (the default; with
`KH2RW_CPU_SKIN` set, or for a model whose corners follow more than one bone, it stays
in its bind pose). It counts toward the 4 models a tick. 0, `-1` (a bad name, a matrix or
time not finite, a slot past 1023, other flags), `-3` past 4 models.

### `model_motion_length(name_ptr, name_len, motion) -> i32` — 1.3
How many ticks motion `motion` of the model lasts, `motion` a slot **number** of its
`obj/<name>.mset` (`model_motion_ticks`, 1.12, takes the motion as text instead). 0 while it
is being read (asking starts the read: ask again a later tick), `-4` when the model has no
such motion, `-1` a bad name or slot.

### `model_pose(name_ptr, name_len, matrix_ptr, bones_ptr, count, flags) -> i32` — 1.6
Draws the model this tick as `model_show` does, in a pose the mod gives: `count` bone
matrices (16 × `f32` each, column-major) in the model's root space, the space
`player_bones` gives Sora's in. Another player's Sora, sent over the LAN (`net`), stands as
he does on his own screen. Skinned on the GPU; drawn in its bind pose when `count` is not
the model's bone count or GPU skinning is off. `flags` 2 lights it as `model_play` does. It
counts toward the 4 models a tick. 0, `-1` (a bad name, `count` not 1..512, a matrix not
finite, other flags), `-3` past 4 models. Its cap is 512 bones and a count over it is `-1`;
`player_set_pose` and `other_pose` take up to 1024 and answer `-3` past that.

### `model_motion_ticks(name_ptr, name_len, motion_ptr, motion_len) -> i32` — 1.12
How many ticks a motion of the model lasts, the motion named by text (1 to 48 bytes): a slot
of `obj/<name>.mset` in decimal (`"550"`), or one of the model's event motions as the event
scripts name them, a folder and a file (`"ex/EEX00010E"`: the game's
`anm/us/ex/<name in lower case>/EEX00010E.anb`; letters, digits and `_` on each side of one
`/`). 0 while it is being read (asking starts the read), `-4` when the model has no such
motion, `-1` a bad model or motion name.

### `model_motion_bones(name_ptr, name_len, motion_ptr, motion_len, time, flags, out_ptr, cap) -> i32` — 1.12
The model's bones in that motion `time` ticks in: each a column-major matrix (16 × `f32`)
in the model's root space with its root's own move taken out, the space `player_bones`
gives Sora's, so they go straight to `player_set_pose` (Sora plays one of the game's own
motions, in any Drive form: they share his skeleton) or `other_pose` (another player's
Sora). `flags` 1 loops it (past its end it goes round from its loop frame; else it holds
its last frame). Writes up to `cap` bones at `out_ptr` and returns how many the model has
(more than `cap`: call again with room for them all); 0 while the motion is being read,
`-4` when the model has no such motion, `-1` a bad name, time or flag. Motions are read
whole once (up to 3600 ticks each, 64 in a session) and kept.

SDK: `model::motion_ticks(name, motion) -> Result<Option<u32>>` and
`model::motion_bones(name, motion, time, flags) -> Result<Option<Vec<Mat4>>>` (1.12).

SDK: `model::show(name, &matrix)`, `model::bounds(name) -> Result<Option<(min, max)>>`,
`model::place(position, yaw, scale) -> Mat4`, `model::play(name, &matrix, motion, time,
model::LOOP | model::LIT)` (1.3), `model::motion_length(name, motion) -> Result<Option<u32>>`
(1.3), `model::pose(name, &matrix, &bones, model::LIT)` (1.6).

### The mod's own models — 1.14

A mod draws models it brings in its `assets/` folder with the calls it draws the game's
with. Two kinds are read, told by the file name's ending:

- **`.glb`** (or a `.gltf` with everything inside it, no second file): read as made
  content's models are. It is drawn as it is, in its own pictures and colours, one glTF
  unit 100 of the game's (a metre is a metre), with the area's fog and without the area's
  light. At most 200,000 triangles. It does not move by itself: its animations and its
  skin are not played, and `model_asset_play` and `model_asset_pose` draw it as
  `model_asset_show` does. Move it with the matrix.
- **`.mdlx`**, the game's own model format, as mod makers' tools write it: drawn as the
  game's models are, with `LIT` and with a pose. A `.mset` of the same name beside it
  (`models/robot.mdlx`, `models/robot.mset`) gives its motions, by slot.

A mod's models share the 4 model draws a tick with the game's models it shows.

### `model_asset(path_ptr, len) -> i32` — 1.14
One of the mod's own models, by its path from below `assets/` (`models/statue.glb`), up
to 16 MiB (and 16 MiB for an `.mdlx`'s `.mset`), up to 8 a mod. Returns the model's number
(from 1); the same path again gives the same number. The file is read on a worker thread,
so the model appears a few frames after it is first shown. `-1` a name that does not end
in `.glb`, `.gltf` or `.mdlx`, or a bad path; `-4` a file the mod does not have; `-3` past
8 models or over 16 MiB; `-5` when the file cannot be read. A file that turns out not to
be a readable model still gets a number: `model_asset_bounds` then says `-4` and the log
says why. It can be called on any screen; the model is read once a field runs.

### `model_asset_bounds(id, out) -> i32` — 1.14
`model_bounds` for one of the mod's models: 6 × `f32` at `out`, its smallest and largest
corner as `model_asset_show` with the identity draws it. 1; 0 while it is being read;
`-4` when the file is not a model the game can read; `-1` a number `model_asset` did not
give.

### `model_asset_show(id, matrix_ptr, flags) -> i32` — 1.14
### `model_asset_play(id, matrix_ptr, motion, time: f32, flags) -> i32` — 1.14
### `model_asset_pose(id, matrix_ptr, bones_ptr, count, flags) -> i32` — 1.14
### `model_asset_motion_ticks(id, motion) -> i32` — 1.14
`model_show`, `model_play`, `model_pose` and `model_motion_length` for one of the mod's
models, with the same matrices, flags (1 loops, 2 lit), limits and answers; `motion` is a
slot of the `.mset` beside an `.mdlx`. `-1` also for a number `model_asset` did not give.

### `model_texture(name_ptr, name_len, place, texture) -> i32` — 1.14
### `model_asset_texture(id, place, texture) -> i32` — 1.14
Puts one of the mod's textures (`texture_create`, `texture_load`, `texture_asset`) on a
model the mod is showing: one of the game's by its name, or one of the mod's own by its
number. Every copy of that model **this mod draws** shows the texture in place of the
model's own texture number `place`: 0 is the first texture the model's parts use, 1 the
next, in the model's order (0..63; a part with no texture of its own has no place, and a
place the model does not have changes nothing). It stays until taken off with `texture`
0; deleting the texture, turning the mod off or reloading it takes it off too, and the
model's own texture comes back. Nothing else changes: not another mod's copy, and not the
game's own copies of that model (to change those, replace the model's file in `files/`).
The texture is drawn with the model's own texture coordinates, so a picture laid out like
the one it replaces fits. 0; `-1` a bad name or number, a place outside 0..63 or a texture
the mod does not have; `-3` past 32 textures on models.

SDK: `model::Asset::load("models/statue.glb") -> Result<Asset>`, then `asset.show(&matrix,
flags)`, `asset.play(&matrix, motion, time, flags)`, `asset.pose(&matrix, &bones, flags)`,
`asset.bounds()`, `asset.motion_length(motion)`, `asset.texture(place, Some(texture))`;
`model::texture(name, place, Some(texture))` for one of the game's.

### `mesh_create(vertices, vertex_count, indices, index_count, width, height, rgba) -> i32` — 1.2
A mesh of the mod's own: `vertex_count` vertices of 36 bytes each (position x, y, z,
normal x, y, z, texture u, v as 8 × `f32`, then the colour as a `u32` 0xRRGGBBAA),
`index_count` indices (`u32`, three a triangle), and the picture it wears (`width` ×
`height` × 4 bytes of straight RGBA, rows top to bottom; `width` and `height` 0 for none).
Returns its id (above 0). Each vertex's colour is multiplied with the picture; the game
adds no shading of its own, so a mod's shading goes into the colours, and `mesh_show`
flag 2 (1.3) adds the area's light as the game's characters take it. A picture's alpha under a
half cuts the mesh out. Both faces are drawn.

`-1` for counts out of range (3 to 65,536 vertices; 3 to 262,144 indices in threes; an
index past the vertices; a picture over 2048 a side; a value not finite); `-3` past 32
meshes or 400,000 vertices in all.

### `mesh_update(id, vertices, vertex_count) -> i32` — 1.2
Replaces the mesh's vertices (the same 36-byte layout, and as many as it was made with):
for a mesh the mod moves itself each tick, as one it skins. 0, `-4` an id that is not
there, `-1` another count or a value not finite.

### `mesh_delete(id) -> i32` — 1.2
0, or `-4` for an id that is not there.

### `mesh_show(id, matrix_ptr, flags) -> i32` — 1.2
Draws the mesh this tick with a column-major 4 × 4 transform (16 × `f32`) in world space,
as `model_show`; call it every tick it should be seen. `flags` 1 draws it in front of the
room, unfogged: a first-person weapon held against a wall is not cut by it. `flags` 2
(1.3, alone or with 1) lights it as the game lights its characters: its colours are
multiplied with the area's light under the mesh (a warm-lit room warms it, a dark corner
darkens it), easing as the mesh moves. Without 2 it is drawn with its own colours only. 0, `-4` an id
that is not there, `-1` a matrix not finite or other flags, `-3` past 32 draws this tick.

SDK: `mesh::Mesh::new(&vertices, &indices, Some((width, height, &rgba)))`,
`mesh.show(&matrix, mesh::FRONT)`, `mesh.update(&vertices)`, `mesh.delete()`.

### `effect_play(id, x, y, z: f32) -> i32` — 1.13
Plays one of the field's system effects (0 to 63; 0 the flash an item gives its user, 16
the level-up sparkle, the others a hit's flashes and sparks) at a place of the room: what
`duel_effect` does, with no duel needed and in the `models` group. 0; `-1` an id out of
range or a number that is not finite; `-2` while the field does not run; `-3` past 16 a
tick. The game has no names for these effects. SDK: `model::effect(id, at)`.

**At a bone.** `player_root` times a bone of `player_bones` is that bone in the world: the
SDK does it as `player::bone_world(index) -> Option<Mat4>` (and `kh2mod::mat4_mul(&a, &b)`
for any two matrices), and the result is what `model_show`, `mesh_show` and `effect_play`
(its last column) take.

---

### `model_shadows(on: i32)` — 1.19
Says whether the models the mod shows cast the game's shadow on the ground (1) or not
(0, as before 1.19); held until changed. The shadow is the model's **own shadow model**,
as the game's characters cast theirs, so it follows the motion or pose the mod plays. It
is there for the game's `obj/` models and for a mod's own `.mdlx` file that has a shadow
model; a `.glb` model and a mesh have none and cast nothing (the log says so once for
each model). The game fades a shadow with height and draws none over a floor it cannot
find. SDK: `model::shadows(on)`.

### `model_asset_clip_count(id) -> i32`, `model_asset_clip_ticks(id, clip) -> i32`, `model_asset_clip(id, matrix_ptr, clip, time: f32, flags) -> i32` — 1.19
The animation clips inside a mod's own `.glb` or `.gltf` model (`model_asset`), so its
animation need not be a second file in the game's format. `model_asset_clip_count` is
how many clips the file has (0 while it is read, and for a model that is not a glTF);
`model_asset_clip_ticks` a clip's length in ticks (0 while it is read; `-1` past the last
clip). `model_asset_clip` shows the model this tick posed by clip `clip` at `time` ticks,
going round with flag 1, held on the last pose without it; it returns what
`model_asset_show` returns, `-1` for a clip past 255 or a time that is not finite. A clip
moves the model's **skin** (its joints): a file with no skin, or one whose clips move
whole nodes only, is drawn in its rest pose.

SDK: `asset.clips() -> Result<Option<Vec<u32>>, Error>` (each clip's ticks; None while
the file is read), `asset.animate(&matrix, clip, time, model::LOOP)`.

### Effects from files — 1.19

The game's effects (a spell's fire, a hit's spark, a door's glow) are programs inside
effect files; each program is an **element** with a number. A mod names a file, waits a
moment while it is read, and starts any of its elements at a place or on a character.
Nothing an effect draws hits anything: pair it with the `attack` group for damage.

### `effect_file(name_ptr, len) -> i32`, `effect_asset(path_ptr, len) -> i32` — 1.19
`effect_file` names one of the game's own files by its path in the player's install as
the game names it (`"magic/FIRE_1.mag"`, an object's `obj/…` file with effects in it):
letters, digits and `_ - . /`, at most 64 bytes, **capitals as the game has them**. It
is read from the install on a worker thread and never copied. `effect_asset` names a file
of the mod's own `assets/` folder in the game's effect format (an effect container, or an
archive that holds one; at most 16 MiB). Both return the file's number (1 and up; the
same name gives the same number); `-1` a bad name; `-2` off the field; `-3` past 16 files
for one mod; `effect_asset` also `-4` no such file and `-5` not an effect file.

### `effect_file_state(file, out) -> i32`, `effect_element(file, index) -> i32` — 1.19
`effect_file_state` is 0 while the file is read, 1 once it can be used (`out` takes one
`i32`, how many elements it has), `-4` when the game has no such file or it holds no
effects, `-1` for a number the mod was not given. `effect_element` gives the element
number at `index` of the file's list (`-1` past the end; `-2` while it is read).

### `effect_start(file, element, x, y, z, yaw: f32) -> i32`, `effect_start_on(file, element, who, id, bone) -> i32` — 1.19
Start an element and return a handle (above 0). `effect_start` puts it at a place in the
room turned by `yaw`. `effect_start_on` binds it to a character so it follows them:
`who` 0 Sora, 1 the party member in place `id` (1 to 3), 2 the enemy `id`; `bone` is the
bone it follows, or `-1` for the character itself. An effect bound to a character lives
by **the game's own rules for bound effects**: many of the game's elements end when the
character's motion changes, as they do in the game. `-1` a number that is not finite, a
bad `who` or bone; `-2` unless the field runs, and while the file is still read; `-3`
past 32 effects running for one mod or 16 started in a tick; `-4` a file that failed, an
element the file does not have, or a member or enemy that is not there.

### `effect_move(handle, x, y, z: f32) -> i32`, `effect_face(handle, x, y, z: f32) -> i32`, `effect_scale(handle, x, y, z: f32) -> i32`, `effect_colour(handle, rgba) -> i32`, `effect_stop(handle, how) -> i32`, `effect_alive(handle) -> i32` — 1.19
Change a running effect. `effect_move` puts it at a place; `effect_face` turns it along a direction;
`effect_scale` sizes it on each axis (0.01 to 100); `effect_colour` multiplies its
colours by `rgba` (`0xRRGGBBAA`; `0xffffffff` is its own). `effect_stop` ends it: `how`
0 at once, 1 to 600 fading over that many ticks, `-1` by ending its loops so it plays
out as the game ends a spell's. Each gives 0; `-1` a bad number; `-3` past 256 changes a
tick; `-4` a handle that is not a running effect of the mod's. `effect_alive` is 1 while
the effect runs and 0 after it ended by itself or was stopped. Effects end when the room
is left and with the mod.

SDK: `effect::File::game(name)`, `File::asset(path)`, `file.elements() ->
Result<Option<Vec<u16>>, Error>` (None while it is read; `Err(Missing)` when it failed),
`file.start(element, at, yaw) -> Result<Effect, Error>`, `file.start_on(element,
effect::On::Sora, None)` (`On::Member(0)` is the first party member, `On::Enemy(id)` an
enemy; `Some(bone)` a bone), and on `Effect`: `move_to`, `face`, `scale`, `color`,
`stop()`, `fade_out(ticks)`, `finish()`, `alive()`.

## Settings (`settings`) — 1.1

The mod's own settings pages, declared in `mod.json` `"settings"` (below). Each page is
a row of the camp menu's **Abilities** character list, after the party and the forms
(only while the mod is starting or running); choosing it opens the page's options in
the Config screen's look. Up / Down picks an option, Left / Right changes it (a choice
wraps, a number stops at its ends), Decide flips a toggle (and steps a choice or number
as Right does), Cancel goes back to the list. The page's `help` shows at the bottom.

The game keeps the values per mod in its data folder, `mod-settings/<mod>.json`, and
writes the file at each change. A kept value for an option the mod no longer has, or one
out of the option's range, is dropped: the option has its default. A value changed in
the menu is what the mod reads on its next tick; read the values each tick rather than
once in `init`.

An option is named `"<page>.<option>"` (`"skate.ride_key"`). Its value is an `i32`: a
toggle 0 or 1, a choice the index of the chosen one (from 0, in `mod.json`'s order), a
number its value, a key (1.3) the key code of the Input section (1–93, mouse buttons
included) or 100 + a pad button (100 South .. 115 Right), 0 for none.

A key option (1.3) shows its key's name ("J", "Space", "Pad South"). Decide on it shows
"Press a key" and the next key, mouse button or pad button pressed becomes its value
(the camp takes no other press meanwhile); Escape leaves the old one. Left and Right do
nothing to it.

### `settings_get(id_ptr, id_len) -> i32`
The option's value; `-1` when the mod has no such option (or the name cannot be one).
A number option whose `min` is below 0 (allowed from 1.13) can hold −1 itself: read such
an option with `settings_value`.

### `settings_value(id_ptr, id_len, out) -> i32` — 1.13
Writes the option's value as an `i32` at `out` and returns 1; `-1` when the mod has no such
option. The same value as `settings_get`, with "not there" kept apart from a value below 0.

### `settings_set(id_ptr, id_len, value) -> i32` — 1.13
Sets one of the mod's own options from code: a menu the mod draws itself can change what
the camp page shows. The value is brought into the option's range (a toggle to 0 or 1, a
choice to one of its choices, a number between `min` and `max`; a key that is no key
becomes 0), is what the camp menu shows from then on, and is kept in the mod's settings
file as the player's own changes are (the file is written once, after the tick, however
many options the tick set). A number is not rounded to the option's `step`: the camp menu
steps on from where the mod left it. 0; `-1` when the mod has no such option. A mod can
set only its own options.

### `settings_text(id_ptr, id_len, out, cap) -> i32`
For a choice: copies the chosen one's `"value"` text (its `"title"` when it has no
`"value"`) into `out`, at most `cap` bytes, and returns its full length in bytes (0 for an
empty value). `-1` when the option is not a choice or not there.

SDK: `settings::get(id) -> Option<i32>`, `settings::value(id) -> Option<i32>` (1.13),
`settings::set(id, value) -> bool` (1.13), `settings::on(id) -> bool` (a toggle that is
on; false when not there), `settings::text(id) -> Option<String>` (up to 256 bytes),
`settings::key_down(id)` / `settings::key_pressed(id)` (the key option's key or button is
held / went down this tick; these also need the `input` permission).

```rust
let key = match kh2mod::settings::get("skate.ride_key") { Some(1) => Key::K, _ => Key::J };
let board = kh2mod::settings::text("skate.board").filter(|m| !m.is_empty());
```

### `mod.json` `"settings"`

```json
"permissions": ["input", "settings"],
"settings": [
  {
    "id": "skate",
    "title": "Skating",
    "help": "Skate 3 riding. Changes apply at once.",
    "options": [
      { "id": "enabled", "title": "Skating", "kind": "toggle", "default": 1 },
      { "id": "board", "title": "Board", "kind": "choice", "default": 0,
        "choices": [ { "title": "Drawn Keyblade", "value": "" },
                     { "title": "Kingdom Key", "value": "W_EX010" } ] },
      { "id": "ride_key", "title": "Ride key", "kind": "choice", "default": 0,
        "choices": ["J", "K", "G"] },
      { "id": "volume", "title": "Skate sounds", "kind": "number",
        "min": 0, "max": 10, "step": 1, "default": 10 }
    ]
  }
]
```

| Key | Meaning |
| --- | --- |
| page `id` | 1 to 24 of `a-z 0-9 _`; unique in the mod. |
| page `title` | The Abilities row and the page's tab (the id when empty). Up to 40 characters. |
| page `help` | Optional; shown at the bottom of the page. Up to 200 characters. |
| page `options` | 0 to 32 options. |
| option `id` | 1 to 24 of `a-z 0-9 _`; unique on its page. |
| option `title` | Shown on the left (the id when empty). Up to 40 characters. |
| option `kind` | `"toggle"`, `"choice"`, `"number"` or `"key"` (1.3). |
| option `default` | The value at first (and for a dropped kept value), brought into range: toggle 0 / 1 (or `true` / `false`), choice index, number, key as its value or its name (`"J"`, `"Space"`, `"Left Shift"`, `"Mouse Left"`, `"Pad South"`, `"None"`; spaces and case do not matter). When left out: 0, or a number's `min`. |
| `choices` | For a choice: 1 to 32, each text (its title) or `{"title", "value"}` (`value` is what `settings_text` gives, up to 64 characters). |
| `min`, `max`, `step` | For a number: whole numbers with `min` <= `max`, `step` 1 or more (default 1). A `min` below 0 needs a game with host API 1.13 (an older game refuses the mod, with the reason on the Mods screen): write `"api": "1.13"` and read the option with `settings_value`. |

At most 8 pages. The menu draws the game's font: letters, digits, space and
`! " % ' * + - . / : ? ,`; other characters show as spaces. Anything written wrong
(a bad id, a kind not listed, a choice with no choices, a number with `min` above `max`, too
many pages, options or choices, pages without the `settings` permission) keeps the mod
from running, with the reason on the Mods screen.

---

## Spawn (`spawn`) — 1.3

The game's own enemies, brought into the room by the mod. A kind is the enemy's model
name (as in the game's `obj/` folder); the list holds the fighters the
game can make, one per model.

### `enemy_kind_count() -> i32`, `enemy_kind_name(index, out, cap) -> i32`
How many kinds; the name of kind `index` (its length, `-4` past the end).

### `enemy_spawn(name_ptr, name_len, x, y, z, yaw: f32) -> i32`
Brings one in at the point (field units, the space of `player_position`) facing `yaw`.
It is made as an area's own spawn points' enemies are: it appears a few frames later and
gets its AI then (in a room of a world; the test room's arena gives it none), shows in
`enemy_count` / `enemy_get`, strikes and is struck, and drops what that enemy drops. 0;
`-4` a kind the game cannot make; `-2` while the field does not run (a menu, a load,
off the field); `-3` past 4 a tick; `-1` a bad name or a value not finite. The mods
together keep at most 24 of their enemies alive in the room, and the room at most 64
enemies; past that a spawn is left out (the log has each one made, `mod_spawn`). A
changed area takes them away with the room's own.

### `enemy_spawn_dummy(name_ptr, name_len, x, y, z, yaw: f32) -> i32` — 1.8
As `enemy_spawn`, but a practice dummy: it takes every hit and shows the damage, its HP
never runs out, and its attacks hurt no one. The same returns and limits.

### `enemy_set_hp(id, hp) -> i32` — 1.13
Sets a living enemy's HP, by its id (as `enemy_get` gives it; any enemy of the room, the
area's own too): at most its maximum, and 0 or less defeats it as a killing hit would, with
its death, its prizes and what the room counts. Applied after the mod's tick. An enemy
that cannot be struck at that moment (`enemy_state` says not targetable: hidden, or in a
scripted moment of its fight) is not defeated by 0; ask again once it can be. A mod's own
change raises no "hit dealt" event (3); a defeat still raises "enemy defeated" (5).

### `enemy_move(id, x, y, z: f32) -> i32` — 1.13
Stands a living enemy at a place (field units), as if it had got there. The game does not check
the place: inside a wall or under the floor is the mod's to avoid (`raycast`).

### `enemy_remove(id) -> i32` — 1.13
Takes an enemy **a mod brought in** out of the room at once: no death, no prizes. `-1` for
one of the area's own enemies, which stay (their rooms and missions count them); defeat
those with `enemy_set_hp(id, 0)`.

All three: 0 when taken; `-2` while the field does not run; `-4` no enemy has that id this
tick; `-3` past 16 changes to enemies a tick; `-1` a number that is not finite. Each is
written to the log (`mod_enemy`, with whether it was done: an enemy gone between the ask
and its turn is left). They can break a fight the game scripted (a boss sent out of its
arena, a mission's enemy defeated early): the mission still counts what happened.

### `prize_drop(kind, x, y, z: f32) -> i32` — 1.14
Drops one prize orb at a place of the room, as a defeated enemy drops them: it pops up,
falls, lies a while and flies to Sora (or a party member) who comes near, and gives what
the game's own orb of that kind gives. `kind` 0 to 8 as `prize_state` lists them (orbs
only: an item's box is not dropped; give an item with `item_set`). 0; `-1` another kind
or a number that is not finite; `-2` while the field does not run or the room has no area
of the game; `-3` past 32 a tick. With 256 orbs lying in the room no more are added (the
call still answers 0). Each is written to the log (`mod_prize`). A room started with no
battle part keeps no prizes: nothing is dropped there. SDK: `spawn::drop_prize(PrizeKind::BigHp, at)`.

### `enemy_act(id, index) -> i32` — 1.18
Starts one of an enemy's own acts, by its place in `enemy_act_name`'s list (Enemies): the
running act and whatever it had queued end first, as when the script changes act itself.
From there the script goes on by its own rules: an act whose conditions do not hold may
hand over to another within a tick or two, and `"dead"`, `"leave"` and the like do what
their names say. 0; `-1` past the last act; `-2` for an enemy with no script, and while
the field does not run; `-4` no living enemy has that id; `-3` past 16 changes to enemies
a tick (counted with `enemy_set_hp`'s).

### `enemy_motion(id, slot) -> i32` — 1.18
Plays one of an enemy's motions, by its slot in the enemy's motion set (0 to 255; the
number `enemy_state` gives). Its script is not told: the running act starts its own next
motion when it comes to one, so this is for a moment's pose or for an enemy whose act is
waiting. A slot the enemy has no motion in changes nothing. The same returns as
`enemy_act`; `-1` for a slot outside 0 to 255.

### `enemy_freeze(id, ticks) -> i32` — 1.18
Holds an enemy still for `ticks` field ticks (1 to 600, ten seconds; 0 lets it go): it
does not think, move, animate or strike, as the game stops enemies while a summon is
called. Ask again before the time is up to keep it held. It can still be struck, and a
blow's reaction plays once it is let go; `enemy_invulnerable` (Attack) keeps it from harm
too. The time does not run under a menu. `enemy_state` shows flag 4 while it is held. 0;
`-1` ticks outside 0 to 600; `-2` while the field does not run; `-4` no living enemy has
that id; `-3` past 16 enemies asked about in a tick.

### `enemy_target(id, who) -> i32` — 1.18
Turns an enemy on a party member: `who` 1 to 3 is the member in that place of
`party_member`'s list (1 the first), 0 gives the enemy back to the game's own choice. The
enemy's script is given that member's place wherever it would be given Sora's, so it
walks to the member and aims its attacks there; while the member is out of the field or
down it is given Sora's again. It holds until changed, until the enemy is gone or until
the room is left. What an attack then hits is still decided by where its volumes land. 0;
`-1` a `who` outside 0 to 3; `-4` no living enemy has that id, or no member stands in
that place now; `-2` while the field does not run; `-3` past 16 enemies directed by one
mod.

SDK: `spawn::kinds() -> Vec<String>`, `spawn::enemy(kind, at, yaw)`,
`spawn::dummy(kind, at, yaw)` (1.8), `spawn::set_hp(id, hp)`, `spawn::move_to(id, at)`,
`spawn::remove(id)` (1.13), and from 1.18 `spawn::act(id, index)`,
`spawn::act_named(id, name)`, `spawn::motion(id, slot)`, `spawn::freeze(id, ticks)`,
`spawn::target(id, Some(member) | None)`.

---

## Party (`party`) — 1.4

The members beside Sora and who stands in the field. The reads are the field's (`-2` off
it); a change is asked for now and done on the field's next ticks, in the order asked, as
far as the party can take it (a join waits for a member loading, a member sent out waits
for a change fading). A mod that asks for none of them changes nothing: the game's own
party rules run. [Rewrite design: the original has two members in the field, a world's
guest taking Donald's or Goofy's place, and no mods.]

### `party_manage(on: i32)`
With 1 the mod decides who stands in the field: the game stops putting members in and out
of the field by the world's party row, keeps every member it has (up to three), and its
Party list and Auto Change swap no one but send events 8 and 9 for the mod to act on. The
Party list then lists every member, one out of the field too. With 0 the game takes over
again at once: a third member leaves (its record kept in the save) and the row decides
who stands. Holds until changed; several mods: any one asking keeps it on, and events 8 to
11 go to every mod, not only the one managing.

### `party_count() -> i32`, `party_member(index: i32, out: i32) -> i32`
How many members beside Sora (0 to 3), in the party's order (the HP gauges' order: the
third gauge sits above Goofy's). `party_member` writes member `index` into 44 bytes at
`out` and returns 1 (`-1` past the end):

| Offset | Type | Field |
| --- | --- | --- |
| 0 | i32 | character (2 Donald, 3 Goofy, a guest's own id) |
| 4 | i32 | object of its body (0 when not known) |
| 8 | i32 | HP |
| 12 | i32 | max HP |
| 16 | i32 | MP |
| 20 | i32 | max MP |
| 24 | i32 | flags: 1 out of the field (sent out, or left out by the row), 2 held out for now (a Drive form, a summon, a limit, an event), 4 busy (a change asked of it has not ended: a load, a fade), 8 down |
| 28..40 | 3 × f32 | position |
| 40 | f32 | facing (yaw) |

### `party_row(out: i32) -> i32`
The world's party row into four i32 at `out`: Sora's slot, the two in the field and the
reserve, each a member type (1 Donald, 2 Goofy, 3 the world's guest, 0x12 none) with bit
7 set when the story locks it. Returns 1 when the save holds the row, 0 when the world
has none yet (the room's own party stands).

### `party_place(kind: i32) -> i32`
The place's party object for member type `kind` (the area's party list: Mulan's object
for type 3 in the Land of Dragons), or 0 when it has none.

### `party_place_friends(out: i32, cap: i32) -> i32`
The place's own party objects (the area's friends list, who stands in a room with no row)
as i32 into `out`, up to `cap`; returns how many there are.

### `party_object_character(object: i32) -> i32`
The character of one of the place's party objects (`-1` an object the place does not
have, or one that is no party member).

### `party_join(object: i32) -> i32`
The place's party object `object` joins as a member of its own: it loads for a moment,
then stands 200 to 300 units from Sora with its own AI, battle voices and HP gauge.
Event 10 says when it stood (or could not load). 0; `-1` an object the place does not
have; `-3` past three members (those asked for this tick count); `-2` while the field does
not run.

### `party_remove(character: i32) -> i32`
The member leaves the party; its record (HP, MP, equipment) stays in the save. Event 11
says when. The last member stays unless the mod manages the party (`party_manage`). 0; `-1` no such member; `-2` while the field does not run.

### `party_out(character: i32, out: i32) -> i32`
With 1 the member fades out of the field (as a party change's leaver does) and stays out;
with 0 it comes back 200 to 300 units from Sora (one that was down stands with a quarter
of its HP). 0; `-1` no such member; `-2` while the field does not run.

### `party_call(character: i32) -> i32`
Sora calls the member by name: his call motion and the line, as in a party change. 0;
`-1` no such member; `-2` while the field does not run.

### `party_stats(index, out) -> i32` — 1.14
A member's battle numbers, by its index in `party_member`'s list: 3 × `i32` at `out`,
Strength, Magic and Defense as the game counts its blows with them (its level and what it
wears counted in). 1; `-1` an index past the last member; `-2` off the field. Its HP and
MP are in `party_member`. A member's level is not given: the rewrite keeps it only in
the save's record, not on the member in the field.

### `party_set_hp(character, hp) -> i32`, `party_set_mp(character, mp) -> i32` — 1.14
Sets a member's HP (kept to 1 up to its maximum) or MP (0 up to its maximum), by its
character number as `party_member` gives it. A member that is down stays down (its KO
runs its own time; `party_out` with 0 brings one back), and HP cannot be set to 0: a
mod does not knock a member out. 0; `-1` no such member in the party; `-2` while the
field does not run; they count among the party's 16 changes a tick. Unlike the rest of
`party`, they do not need `party_manage`. Written to the log (`party_mod_op`).

The changes together: at most 16 a tick (`-3` past that).

SDK: `party::stats(index) -> Option<MemberStats>`, `party::set_hp(character, hp)`,
`party::set_mp(character, mp)` (1.14), `party::manage(on)`, `party::members() -> Option<Vec<Member>>`, `party::row()`,
`party::place(kind)`, `party::place_friends()`, `party::object_character(object)`,
`party::join(object)`, `party::remove(character)`, `party::out(character, out)`,
`party::call(character)`, `party::kind_of(character)`, `party::MAX`, `party::kind`.

---

## Net (`net`) — 1.6

UDP packets to and from other games on the player's own network: IPv4 only, no TCP, no names (no DNS). Only addresses of a local network are reached or heard: the private ranges (10/8, 172.16/12, 192.168/16), link-local (169.254/16), loopback (127/8), 255.255.255.255 and a private network's own broadcast, taken to be `x.y.z.255` (the broadcast of a /24; on a network with another mask, send to 255.255.255.255).

A packet to anywhere else is refused (`-1`) before it is sent, and packets from elsewhere are dropped: a mod cannot reach a server on the internet. Every IPv6 address is refused too. The Mods screen says a mod with this permission uses the network, and Windows may ask the player to let the game through its firewall the first time.

From 1.21 the players may be on one **VPN** instead. A VPN that gives private addresses is a network as any other. Three give their PCs addresses that are not private ones: Hamachi (25.0.0.0/8), Radmin VPN (26.0.0.0/8) and Tailscale (100.64.0.0/10). The first two are other people's addresses on the internet, the third the carriers' own, so such an address is reached and heard only while this PC is on that VPN itself: a packet to it would leave from this PC's own address of the same range, and what goes to the internet would not.

A mod needs nothing for it; older mods get it too. On any other PC those ranges are refused as before. The way is looked up in the system's own table and kept for five seconds; at most four new addresses are looked up in a tick (past that, `-1`: send again on the next).

An address is 6 bytes: the four octets, then the port (`u16`, little-endian).

| Function | Does |
| --- | --- |
| `net_open(port) -> i32` | a socket on `port` of every interface (0: any free port; 1..1023 refused), broadcast allowed, never blocking; its handle, `-3` past 4 sockets, `-5` the port is taken |
| `net_close(handle)` | closes it (also when the mod stops) |
| `net_port(handle) -> i32` | the port it is on, `-1` no such socket |
| `net_send(handle, to_ptr, data_ptr, len) -> i32` | sends `len` bytes (at most 8192) to the address at `to_ptr`; bytes sent, `-1` (not a local address, port 0, too long, past 64 sends in this tick of the mod's, no such socket), `-5` the system refused |
| `net_recv(handle, out, cap, from_ptr) -> i32` | the next packet that came: its bytes in `out` (cut to `cap`), the sender's address at `from_ptr`; its length (0 also for an empty packet), 0 none waiting, `-1` no such socket, `-5` the system reported an error |
| `net_local_ip(out) -> i32` | writes this PC's address on its network (4 bytes); **0** when written (not 1), `-4` when the PC's route out does not leave from a local address |
| `net_vpn_ip(out) -> i32` | 1.21. Writes this PC's address on a VPN whose addresses are not private ones (above), the first it is on: what a friend on that VPN types. **0** when written, `-4` when it is on none |

The functions answer on every screen, so a lobby on the title keeps its players.

SDK: `net::Socket::open(port)`, `.send(addr, &bytes)`, `.recv(&mut buf) -> Option<(len,
Addr)>`, `.port()`, `.close()`, `net::Addr { ip, port }`, `Addr::broadcast(port)`,
`Addr::parse(text, port)`, `net::local_ip()`, `net::vpn_ip()` (1.21), `net::PACKET`, `net::SENDS_PER_TICK`.

---

## Session (`session`) — 1.6

What a mod that plays with others asks of the game as a whole.

| Function | Does |
| --- | --- |
| `title_continue() -> i32` | asks the title to leave as its Continue does, to the world map. It returns 0 whenever the screen is the title and `-2` on any other; it does not look at who holds the title. The title acts on the ask only while a mod's title row holds it (after event 12 and before `title_release`; any mod's row, not only the caller's): the title is then given back and leaves at once. Asked while no row holds the title, the ask waits and is taken the next time one does |
| `travel(world, area, entrance) -> i32` | goes to field area `area` of world `world` at `entrance` (the numbers `area_id` gives; a made world's from `world_find`): a room of the same world as a warp, another world as a door to it (the field starts there), from the world map as a landing. Taken when the field or map can go (no menu, no area change, no landing menu); one ask is kept for all mods and the last wins. 0, `-1` a bad number |
| `travel_program(world, area, entrance, map, btl, evt) -> i32` | 1.21. As `travel`, entering the room by the map, battle and event programs named: the ones another player's room runs (`area_programs`), so that both are in the same room, or a boss fight's (its battle program places the boss and starts its mission). -1 for a program keeps the story's own. 0, `-1` a bad place or a program below -1 or past 32767 |
| `area_programs(out) -> i32` | 1.21. Writes the map, battle and event programs the field's room runs (three i32); **0** when written, `-2` off the field |
| `travel_cancel() -> i32` | 1.21. Takes back a `travel`, `travel_program` or `travel_world_map` the game has not begun: one is kept while a menu is open or another area change runs, and would be carried out long after it was right. Any mod's ask, since one is kept for all. 0 |
| `story_on() -> i32` | 1.21. 1 while the field plays the game's story, whose events and flags a mission's end sets off and the player's save keeps; 0 in the sandbox. As the field last had it, off the field too |
| `travel_world_map() -> i32` | from a field to the world map, as a world point's World Map; 0. It replaces a `travel` not yet taken (and the other way round) |
| `debug_menu_allow(on)` | whether F3 opens the debug menu; an open one shuts when it is locked. One lock for all mods: the last call wins. Back to allowed when the mod that last set it stops (a trap, turned off, a reload of the mods) |
| `area_entrance() -> i32` | the field's place, read together: world × 65536 + area × 256 + the entrance it came in by (the third number `travel` takes); `-2` off the field — 1.7 |
| `mission_start(name_ptr, len) -> i32` | 1.17. Starts one of the game's missions in this room by its file's name (1 to 32 bytes of letters, digits, `_` and `-`), as the room's setup starts its own: its script runs, its counts, timer and gauges show, its objective goes on the information bar, and it ends cleared or failed as the script decides. 0 asked; `-1` a bad name; `-2` off the field, while it is held, or while a mission is in the room (running, cleared or failed: `mission_state`); `-3` a second ask in one tick. The start is told by kind 44 (0, with number 0), within a few ticks; a name the game has no mission for by kind 44 with 3, to the asking mod. A mission's script is written for its own room: it looks for that room's enemies, objects and zones, and in another room it finds none of them (its counts stay 0 and it may never end). An ask made while the room's own mission is still to start (the room's first moments) is dropped |
| `mission_stop() -> i32` | 1.17. Drops the mission **this mod** started, as a room change drops a room's: its script stops and its widgets go; what the script already changed in the room stays, and no kind-44 event follows. 0 asked, `-2` when no mod's mission runs or off the field. Another mod's mission, and the room's own, are left alone |

SDK: `session::title_continue()`, `session::travel(world, area, entrance)`,
`session::travel_world_map()`, `session::allow_debug_menu(on)`, `session::entrance()`, `session::place()` (world, area, entrance),
from 1.17 `session::mission_start(name)`, `session::mission_stop() -> bool`, and from 1.21
`session::travel_program(world, area, entrance, [map, btl, evt])`, `session::programs()`,
`session::travel_cancel()`, `session::story_on()`.

### Cutscenes — 1.15

A mod can play a cutscene in place of the room: one of the game's own event scenes, or one
the mod made (a scene recipe, `create/cutscenes/<name>.json` in the mod's files or its
made files). The game does what it does for a scene of its own story: it keeps Sora's
place, leaves the room, plays the scene on the cutscene screen (`screen` is 5 meanwhile;
the player can pause and skip it as any scene) and then starts the room again with Sora
where he stood. The room starts as it does after any scene: its enemies are new, and
anything of the mod's that lives a tick (prompts, shown models) is to be placed again.

Event 31 tells **every** mod when a scene that takes the room away begins (a = 1, as the
room is left) and when it has ended (a = 0, in the first tick of the room that follows),
for the game's own story scenes too; b is the asking mod's ask number, so a mod knows its
own. The scenes a room plays inside itself without leaving (a chest's camera, a mission's
opening) are event 15's, not this one's.

Asked while the field is free (no menu, no event, no talk, no duel); `-2` otherwise, and
on a game that cannot hand over to the cutscene screen.

### `cutscene_play(world, area, event_ptr, len) -> i32` — 1.15
One of the game's own scenes: the world and area numbers of the room it belongs to (as
`area_id` gives them) and the event's name in that room's script file, one to four ASCII
letters and digits (`206`, `261a`). Most are numbers; the names are the game's own, and
the same number in another room is another scene. Returns the ask's number (1 and up).

A scene the game has not got is refused: event 31 with a = 2 and the ask's number, and
the game's log then lists the events that room has, which is how to find the names.

`-1` a world or area past 255, a name not of 1 to 4 letters and digits; `-2` not now;
`-3` the mod already asked for a scene this tick.

### `cutscene_play_made(name_ptr, len) -> i32` — 1.15
One of the mod's own made scenes by its file's name without `.json` (letters, digits, `_`
and `-`, up to 64). Returns as `cutscene_play`; a name the mod has no scene for is
refused by event 31 (a = 2). In event 31 a made scene has c = 0.

SDK: `cutscene::play(world, area, "206") -> Result<u32, Error>`,
`cutscene::play_made("intro")`; `Event::Cutscene { state, ask, scene }`.

---

## Players (`players`) — 1.7

Other players' Soras in the room and their Gummi ships on the world map, from what their games send. The game gives this Sora's state as bytes; the mod sends them to the other games (with `net`, say), whose mods hand them to `other_show`. Each game then shows that player as another Sora of the room: his own motions, Keyblade and Drive forms, his body in the way of this Sora's, one to six ticks behind his game (as evenly as the network brings the states) and gliding between them.

Each game moves only its own Sora: what another one does is only shown. Outside a duel he is no lock-on target (the lock-on passes him by); while a duel is on, the Soras it is against can be locked on. Slots are 1 to 3 (0 is this game's own Sora). The bytes are the game's own and change shape between game versions: send them as they are, to the same version.

The slots, the seat, the shown enemies and the duel are one state for all mods: see [Several mods at once](#several-mods-at-once).

| Function | Does |
| --- | --- |
| `player_state(out, cap) -> i32` | this Sora's state this tick in `out`, and in a game that shows another's enemies his blows on them, for that game; its length (at most 2048; 512 before 2026-12-21), `-2` off the field, `-3` `cap` too small |
| `other_show(slot, tick, ptr, len) -> i32` | another player's state (`player_state`'s bytes from his game), stamped with his game's tick, one for each tick of it. Hand over every one as it comes, a late one too: it fills in what has not been shown yet. A tick 600 or more behind the newest is a game started again. His Sora comes into the room if not there. 0, `-1` a bad slot or length (bytes that do not read are dropped) |
| `other_hide(slot) -> i32` | his Sora leaves the room; 0 |
| `other_pose(slot, ptr, count, flags) -> i32` | 1.10, sticky: his Sora is drawn in this pose (as `player_set_pose` takes one: `count` matrices of 16 f32, each bone in his root's space, for the body the other players wear on Sora's skeleton) instead of his motion, blended in and out over 8 frames; flags bit 0 puts his Keyblade away. `count` 0 gives him his motion back. A pose that does not hold every bone of the body shown is not drawn. 0, `-1` a bad slot or a number that is not finite, `-3` more than 1024 bones |
| `other_body(slot, shown) -> i32` | 1.20, held until changed: with `shown` 0 the game does not draw his body and Keyblade. He is in the room as before (his place, his blows and the hits he takes, his gauge, `other_at`), so a mod can show him as another character: it draws one of the game's models by name (`model_show`, `model_play`) or a model of its own (`model_asset_show`) at `other_at`'s place and facing each tick, in the motion it picks from what his state says he is doing. `shown` 1 draws his Sora again. 0, `-1` a bad slot |
| `other_at(slot, out) -> i32` | where the field shows his Sora, or the world map his ship: 7 floats (x, y, z, yaw, the height over his head, then x and y on the HUD canvas); 1 with a canvas point, 0 off the screen (the seven floats are still written, the canvas point as 0, 0), `-4` not shown, `-1` a bad slot |
| `other_gauge(slot, out) -> i32` | where the field's party gauge showing him stands (other players fill the party gauges after the members, with Sora's face): 3 floats (x and y of the ring's centre on the HUD canvas, its radius); **0** when written (not 1), `-4` while no gauge shows him, `-1` a bad slot |
| `ship_state(out) -> i32` | this game's Gummi ship on the world map: 4 floats (x, y, z, yaw); **0** when written (not 1), `-2` off the map |
| `other_ship(slot, tick, ptr) -> i32` | another player's ship (4 floats as `ship_state` gives them): a copy of the ship flies there on this map; 0, `-1` a bad slot or a number that is not finite |
| `other_ship_hide(slot) -> i32` | his ship leaves the map; 0 |
| `enemies_state(out, cap) -> i32` | this room's fighting enemies this tick (where each stands, its motion and frame, the shapes that push a Sora), their attacks, the blows on them lately, what the fallen ones left and the sounds and effects their scripts start, in `out`; its length (at most 7168; 4096 before 2026-12-21), `-2` off the field or while this game shows another's, `-3` `cap` too small |
| `enemies_show(me, tick, ptr, len) -> i32` | another game's enemies (`enemies_state`'s bytes from its game, or some whole parts of them, below), stamped with its tick, late ones too: this game places none of its own and shows those where that game has them, in the same room (none in another). `me` is the slot that game shows this game's Sora in: its enemies' attacks come with them, and this Sora takes each that touches him once, with this game's own defence, abilities and HP; they push him as his own room's do, and he gets the EXP and his own prizes of each that falls. 0, `-1` a bad slot or length |
| `enemies_hide() -> i32` | this game runs its own enemies again; 0 |
| `players_seat(seat) -> i32` | this game's seat in the party (0 the host, up to 3), or `-1` out of one: each seat's player is Sora in that seat's colours: seat 0 as the game draws him, seats 1 to 3 with his clothes recoloured (green with white trims, purple with pink, orange with slate), his Drive forms' models too; it is only a look, his moves and attacks stay his. The other players' colours follow from their slots. 0, `-1` a bad seat |
| `players_fall_waits(on) -> i32` | 1.21, held until changed: with `on` not 0 a Sora whose HP ran out waits where he lies while no other player stands in his room, instead of getting the game over. For a mod that then takes him along (`travel`): he stands up with half his HP as he goes. Without it the last one down in a room gets the game over. 0 |
| `players_face(seat, out, cap) -> i32` | 1.7: seat `seat`'s HUD face as the field draws it, for the mod's own screens: width and height (u16 each), its layout (0: in Sora's face sheet's places, his three faces; 1: one picture of the whole face), a zero, then straight RGBA. Set once the field has read the party's faces (in a party), and kept over a mod's restart. The byte count, `-2` none for that seat, `-3` `cap` too small, `-1` a bad seat |

`enemies_state`'s bytes are parts one after another, each its length first (u16, not
counting itself). A part is at most 1154 bytes with it (one long thing alone can be more)
and is of use without the others, so a mod sends each in a packet of its own, or a few that
fit one: a packet over about 1,400 bytes is cut in pieces on its way and lost with any of
them. `enemies_show` takes any number of whole parts of one tick, in as many calls as there
are packets; what a lost part held is filled in from the ticks around it.

With other players' Soras in the room, the game whose enemies the others show sends each of its enemies after the nearest standing Sora, its own or another player's, and looks for a nearer one now and then (as KH Connected's Divided Hearts sends each half's enemies after its own Sora; the original has one): one at least 300 nearer than the Sora it is after, and a boss not in the four seconds after it chose him or the two after its attack reached him. A Sora who is down is got up by another player's Cure in its reach, or his item for the whole party.

An attack hits every Sora it touches, whichever the enemy is after; the attacks go out in `enemies_state` and each player's game tests them on its own Sora. Hits on the enemies count from every Sora. A fallen enemy's EXP and prizes are each player's own: every game rolls and drops them for its Sora by his abilities.

When the mod that last changed them stops (a trap, turned off, a reload of the mods), or
no running mod with the `players` permission is left, every other Sora and ship goes, the
seat and the poses are forgotten, any duel ends and this game runs its own enemies again.

SDK: `players::state()`, `players::show(slot, tick, &bytes)`, `players::hide(slot)`,
`players::at(slot) -> Option<Shown>` (`position`, `yaw`, `top`, `screen`), `players::gauge(slot)`,
`players::ship()`, `players::show_ship(slot, tick, position, yaw)`,
`players::hide_ship(slot)`, `players::STATE_BYTES`, `players::enemies()`,
`players::show_enemies(me, tick, &bytes)`, `players::hide_enemies()`, `players::ENEMY_BYTES`,
`players::set_seat(Some(seat))`, `players::face(seat) -> Option<Face>`,
`players::pose(slot, &bones, hide_weapon)`, `players::clear_pose(slot)` (1.10).

### Duels — 1.9

This game's Sora can fight the other players' Soras the mod names (as KH Connected's duels do). Each game judges its own Sora's blows (his Keyblade's and body's attack windows, his spells, and since 1.11 every other attack of his side that strikes the room's enemies: a created move's, a code mod's `attack_sphere`, his party's, a summon's and a limit's volumes, Strike Raid's thrown Keyblade among them) against the others' bodies as it shows them, with their guards, their Reflect, the record that lets one attack hit a Sora only so often, and their flinches: a flinch (a light hit's hurt motion) has no invulnerable frames, a knock-down, its getting up and a dodge keep theirs.

A Sora takes one blow a tick. A Magnet makes him flinch and pulls him toward it. What lands goes out as bytes for the struck player's game, which takes it on its own Sora by his own defence, abilities and HP, with the duel's rule on top: attacks × `damage`, hits on Magic × `magic` instead, and no hit more than `hit_cap` % of his max HP.

The struck game plays the hit's sound and spark and his reaction; a knock-out is not a game over. While a duel is on the room does not pause, no door leads out, the Drive gauge works as in battle, the others' Soras can be locked on and the debug menu's Invincible is turned off.

| Function | Does |
| --- | --- |
| `duel_set(mask, damage, magic, hit_cap, flags) -> i32` | starts a duel against the slots in `mask` (bit 1 slot 1 ... bit 3 slot 3, so 2, 4 and 8; 0 ends it), with `damage` and `magic` in hundredths (50 to 1000; KH Connected's are 300 and 150), `hit_cap` 1 to 100 (100: no cap; KH Connected's 40), `flags` bit 0 *defender wins* (a blow the striker's game saw land misses if the struck Sora cannot be hit by the time it arrives). Starting one clears the tallies. 0, `-1` a bad number |
| `duel_hits(slot, out, cap) -> i32` | the blows this Sora landed on slot `slot`'s lately (each is in the bytes for half a second, in case messages are lost: the struck game takes each once), for the mod to send to that player's game. The byte count (at most 2048), **`-2`** (not `-4`) when there are none, `-3` `cap` too small, `-1` a bad slot |
| `duel_take(slot, ptr, len) -> i32` | slot `slot`'s blows on this Sora (`duel_hits`'s bytes from that player's game, about this game); they land on the next tick. 0, `-1` a bad slot or length |
| `duel_tally(slot, out) -> i32` | 3 u32 in `out`: blows this Sora landed on slot `slot`'s, slot `slot`'s blows taken here and the HP they took, since the duel began. 1 while a duel is on, 0 not, `-1` a bad slot |
| `duel_refill() -> i32` | this Sora back to full for a new round on the next tick: HP, MP, the Drive gauge, out of any form, up from a knock-out. 0 |
| `duel_speed(hundredths) -> i32` | 1.11. The field's speed while the duel is on, in hundredths of its own (10 to 100; 0 or 100 its own again): the field (motions, effects, physics) steps that much less often, the mod and the network run on (KH Connected's knock-out slow motion is 33 for a second). The duel's end gives it back. 0, `-1` a bad number |
| `duel_effect(id, x, y, z) -> i32` | 1.11. One of the field's system effects (0 to 63; 0 the flash an item gives its user, 16 the level-up sparkle) at a world place, while a duel is on. 0, **`-2`** (not `-4`) with no duel, `-1` a bad number. At most 16 are kept between two field ticks, for all mods together: one asked for past that still returns 0 and is dropped, so a mod cannot tell (keep to a few a tick) |

The bytes are the game's own: send them as they are, to the same version. A mod keeps
the match itself: its rounds, its clock and who won (from HP: this Sora's from
`player_hp`, the others' from what their games send). The game event `Hit` comes for each
blow this Sora takes, its attacker `-33`.

### `players_version() -> i32` — 1.14
One number for the format of every block of bytes this group hands out for another game
(`player_state`, `enemies_state`, `duel_hits`): `player_state`'s format × 65536 +
`enemies_state`'s × 256 + `duel_hits`'s (this build: 9, 9 and 1, so `0x090901`). Two
games can exchange those bytes only when their numbers are equal: send it in the mod's
first packet and refuse a game whose number differs, saying so on the HUD, instead of
handing `other_show` bytes of another layout (which it refuses with `-1`, one call at a
time). The number changes only when a layout does; a game update that leaves the layouts
alone keeps it. `-2` before the game has set it (never, once a mod runs). It says
nothing about the mod's own packets: version those yourself.
SDK: `players::version() -> Option<u32>`.

SDK: `duel::start(slots, Rules { damage, magic, hit_cap, defender_wins })` (`slots` a list
of slot numbers, which it turns into `mask`), `duel::stop()`,
`duel::hits(slot)`, `duel::take(slot, &bytes)`, `duel::tally(slot) -> (Tally, bool)`,
`duel::refill()`, `duel::speed(k)` (1.11, `k` of the field's own speed), `duel::effect(id, at)`
(1.11), `duel::HIT_BYTES`. Since 1.11 each `duel_set` that starts or restarts a duel (a
rematch) counts the tallies from 0; 1.9 kept the counts of a duel already on.

---

## Save (`save`) — 1.3

The game's progress: munny, the item stock, Sora's ability slots, the Drive gauge, story
flags, and from 1.13 Sora's numbers and equipment (read only). **A save the player makes afterwards keeps what a mod changed**, so the Mods
screen shows a mod with this permission with a warning in its colour. Reads answer in the
field (`-2` off it, or in a room without that state, such as the test room's arena for
munny). Changes are taken only while the field runs (`-2` in a menu, a load, a cutscene or
off the field), applied after the mod's tick in the order asked, and written to the log
(`mod_save`). One mod may ask for 256 changes a tick; one more answers `-3`.

| Function | Does |
| --- | --- |
| `munny() -> i32` | munny, `-2` none |
| `munny_set(n) -> i32` | sets it (kept to 0..999,999) |
| `item_count(id) -> i32` | how many of item `id` (the game's item number) the stock holds |
| `item_set(id, count) -> i32` | sets that (0..99; 0 takes the item out); the room's stock and the camp's |
| `ability_slots(out, cap) -> i32` | writes Sora's 80 ability slots (`u16` each: the ability number, bit 15 equipped, 0 empty); how many written |
| `ability_slot_set(index, value) -> i32` | writes slot `index` (0..79); his abilities are rebuilt from the slots as when the camp menu closes |
| `drive_gauge(out) -> i32` | writes 3 × `i32`: the part of a bar filled (0..100), full bars, bars; returns 1, `-2` off the field |
| `drive_gauge_set(level, max) -> i32` | full bars and bars (`level` ≤ `max` ≤ 9; `-1` else). The part of a bar filled stays as it is |
| `drive_gauge_fill(part, level) -> i32` | 1.13. The gauge's fill: `level` full bars (0 to its bars) and `part` of the next one (0..99). A full gauge shows its part as 100 whatever `part` says. `-1` out of range |
| `player_stats(out, cap) -> i32` | 1.13. Writes up to `cap` × `i32`: level, EXP gathered in all (−1 in a room that keeps none), Strength, Magic, Defense, AP, HP maximum, MP maximum, Drive form (0 none, 1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final, 6 Antiform), with his equipment and abilities counted in, as the camp's Status page shows them. A room started with no battle part (a test room config with no `enemy` section) keeps none of the battle numbers: Strength, Magic, Defense and the HP maximum read 0 there and EXP reads −1. Returns how many there are (9; a later version may add more at the end), `-2` off the field |
| `equipment(kind, out, cap) -> i32` | 1.13. Writes up to `cap` × `i32`, the item numbers Sora wears, one per slot (0 an empty slot): `kind` 0 his Keyblade (one), 1 armor, 2 accessories, 3 the battle items in his item slots. Returns how many slots, `-1` another kind, `-2` off the field. Read only: equipping is the camp menu's |
| `magic_level(magic) -> i32` | 1.14. A spell's level: 0 not learned, 1 to 3 (Fire, Fira, Firaga). `magic` 0 Fire, 1 Blizzard, 2 Thunder, 3 Cure, 4 Magnet, 5 Reflect (kind-19 events' numbers). `-1` another number, `-2` off the field |
| `magic_level_set(magic, level) -> i32` | 1.14. Sets it (0 to 3; 0 takes the spell away), as the debug menu's Magic page does: the Magic menu, the shortcuts and the cast follow at once. 0, `-1` out of range, `-2` off the field, `-3` past the group's 256 changes a tick |
| `form_state(form, out) -> i32` | 1.14. A Drive form's own level: 3 × `i32` at `out`, its level (1 up), its EXP as the game keeps it, and 1 when Sora has the form, 0 when not. `form` 1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final, 6 Antiform (the game gives it no levels: it reads level 1). Returns 1, `-1` another form, `-2` off the field. Read only |
| `summon_state(out) -> i32` | 1.14. The summons' level, which they share (1 up), and its EXP: 2 × `i32`. Returns 1, `-2` off the field. Read only |
| `equip(kind, slot, item) -> i32` | 1.16. Sora wears `item` there, as the camp's Equip does it: `kind` 0 his Keyblade (`slot` 0), 1 an armor slot, 2 an accessory slot (slots from 0, as `equipment` lists them). The item comes **out of the stock** and the one worn goes back to it; his abilities and stats follow at once and a Keyblade changes in his hand. `item` 0 empties an armor or accessory slot. 0 (also when he wears it already); `-1` no such slot, an item of another kind (a Keyblade is kind 2, armor 14, an accessory 15: `item_kind`), or no Keyblade; `-2` off the field or before the item names are read; `-4` an item the game has not got, or none in the stock |
| `world_state(world) -> i32` | 1.17. A world's state on the world map, by the game's world number (`area_id`'s): 0 hidden, 1 seen (drawn, closed), 2 open, 3 and up as the game counts later visits. `-1` a number that is no world, `-2` off the field |
| `world_state_set(world, state) -> i32` | 1.17. Hides (0), shows closed (1) or opens (2) a world. The world map shows it the next time it is entered. Nothing else of the story moves: a world opened before the story reaches it has its rooms in whatever state the story flags leave them. 0, `-1` out of range, `-2` off the field, `-3` past the group's 256 changes a tick |
| `menu_flag(flag) -> i32`, `menu_flag_set(flag, on) -> i32` | 1.17. The save's menu flags (224 of them): the bits Jiminy's Journal reads for which characters, chapters and records it lists, and which the game sets as the story goes. 1 set, 0 not; the set returns 0. `-1` past the last flag, `-2` off the field. Numbers are the game's own and have no names here |
| `chest_opened(bit) -> i32`, `chest_opened_set(bit, on) -> i32` | 1.17. Whether the chest with that bit (`chest_bit`, World) has been opened, and marking it so or not: the Journal's treasure count follows. A chest standing in the room keeps its look until the room is entered again; clearing a bit gives the chest and its item back on the next visit. `-1` bit 0 or past the last (512), `-2` off the field |
| `puzzle_piece(puzzle, piece) -> i32`, `puzzle_piece_set(puzzle, piece, on) -> i32` | 1.17. Whether a puzzle piece is owned (`puzzle` 0 to 9, `piece` its number in that puzzle, below 64), and giving or taking one: the Journal's Puzzle page has it at once. 1 owned, 0 not; `-1` out of range, `-2` in a room with no camp menu, and off the field |
| `synthesis_state(out, cap) -> i32` | 1.17. The Moogle workshop: up to 4 × `i32`, the Moogle's level (0 to 8), its EXP, how many results the list knows and how many were made at least once. Returns how many it wrote, `-2` off the field. Read only |
| `synthesis_stock(item) -> i32`, `synthesis_stock_set(item, count) -> i32` | 1.17. How many of a material (its item number) the Moogle holds: what was handed over at a workshop, kept apart from the stock Sora carries (`item_count`). The set takes 0 to 999. `-4` an item that is no material, `-1` a count out of range, `-2` off the field |
| `shop_stock(signal, item, how) -> i32` | 1.17. Changes what a shop sells while the mod is on: `how` 1 the shop sells `item` too (after its own goods), 2 it does not sell it, 0 lets the mod's change for that item go. The shop screen prices an added item as the game's price table does (an item with no price there costs 0). Not kept in the save: the change holds while the mod asks for it, like `damage_scale`. 0, `-1` a bad `how`, or an item of a kind the shop screen has no page for (an ability, a key item, a recipe), `-2` before the shops and the item names are read, `-4` no such shop or item, `-3` past 64 changes a mod |
| `player_exp_add(exp) -> i32` | 1.17. EXP for Sora (1 to 9,999,999), given as an enemy's is: every level it brings comes with its stats, its ability and the level-up panel, and kind 17 and kind 35 tell it. 0, `-1` out of range, `-2` off the field and in a room that keeps no EXP (`player_stats` reads −1 there) |
| `form_level_set(form, level) -> i32` | 1.17. Raises a Drive form (1 Valor, 2 Wisdom, 3 Limit, 4 Master, 5 Final) to `level` (up to 7) by giving it the EXP that takes through the game's own level-up, so each level brings what the game gives with it: the form's growth, Sora's movement ability, the longer gauge, the panel. 0 asked (and 0 for the level it already has), `-4` a form Sora has not got, `-1` out of range or **below** its level (levels only go up), `-3` above the game's cap (2, and one more for each form owned), `-2` off the field |
| `summon_level_set(level) -> i32` | 1.17. Raises the summons' shared level (up to 7) in the same way, through the game's own EXP step; it stops at the game's cap for the charms owned. 0, `-1` out of range or below the level now, `-2` off the field |
| `story_flag(flag) -> i32` | 1 set, 0 not, `-2` without an area |
| `story_flag_set(flag, on) -> i32` | sets a story flag (its script runs, as when the game sets it) or clears it (nothing runs) |

Changing story flags can put a world in a state the game never reaches on its own: change
only flags whose meaning you know. Numbers are the game's own; items and abilities have
names through `item_find` / `item_name` (1.3), story flags have none.

SDK: `save::munny()`, `save::set_munny(n)`, `save::item_count(id)`, `save::set_item(id,
n)`, `save::ability_slots()`, `save::set_ability_slot(i, v)`, `save::EQUIPPED`,
`save::drive_gauge()`, `save::set_drive_gauge(level, max)`, `save::story_flag(f)`,
`save::set_story_flag(f, on)`, and from 1.13 `save::fill_drive_gauge(part, level)`,
`save::stats() -> Option<Stats>`, `save::equipment(Worn::Armor) -> Option<Vec<u16>>`, and
from 1.14 `save::magic_level(Magic::Fire) -> Option<u8>`, `save::set_magic_level(magic,
level)`, `save::form(form) -> Option<FormState>` (`level`, `exp`, `owned`),
`save::summon_level() -> Option<(u8, i32)>`, and from 1.16 `save::equip(Slot::Keyblade |
Slot::Armor(n) | Slot::Accessory(n), item)`, and from 1.17 `save::world_state(world)`,
`save::set_world_state(world, state)`, `save::menu_flag(f)`, `save::set_menu_flag(f, on)`,
`save::chest_opened(bit)`, `save::set_chest_opened(bit, on)`, `save::puzzle_piece(puzzle,
piece)`, `save::set_puzzle_piece(puzzle, piece, on)`, `save::synthesis() ->
Option<Synthesis>` (`level`, `exp`, `known`, `made`), `save::synthesis_stock(item)`,
`save::set_synthesis_stock(item, n)`, `save::shop_add(shop, item)`,
`save::shop_remove(shop, item)`, `save::shop_reset(shop, item)`, `save::add_exp(n)`,
`save::set_form_level(form, level)`, `save::set_summon_level(level)`.

From 1.17 a Drive form's level and the summons' level can be raised, through the game's own EXP and level-up code, so that a level comes with everything the game gives with it. They cannot be lowered: taking a level back would mean taking back the abilities and the growth it gave, and the game has no step for that.

A party member's level is not set at all: in the rewrite a member's level is a number in the save's record that the field does not yet turn into stats or abilities (members fight on their first row), so a call that "set" it would change nothing the player could see. The party members' numbers are in Party (`party_stats`).

Jiminy's Journal has no entries of its own to set: each page is worked out from the story flags, the menu flags, the chests, the puzzle pieces and the records, and those are what a mod changes.

---

## Room (`room`) — 1.18

Changes to the room Sora is in, for this visit: solid shapes of the mod's own, exits shut,
the room's fog, tint and light, its people and chests hidden. Everything here ends when
Sora leaves the room and when the mod stops, and none of it reaches the story or the
save: ask again on a kind-1 event (the area changed) to keep something from room to room.
The reads that go with them are in World (`exit_state`, `room_fog_get`,
`room_light_get`, `npc_state`, `chest_state`).

### `solid_box(key, x, y, z, hx, hy, hz, yaw: f32) -> i32`, `solid_clear(key) -> i32` — 1.18
`solid_box` puts a solid box in the room, or moves the one the mod already has under that
`key`: its centre (field units), its half sizes (1 to 5000 each) and its turn about the up
axis. It joins the room's own collision as the game's moving platforms and doors do:
Sora, the party and the enemies stand on it and are stopped by it, attacks strike it, the
camera stays out of it. A box that is moved carries whoever stands on it. It is **not
drawn**: show a model or a mesh where it is. `raycast`, `floor_y` and
`collision_triangles` do not see it (they read the map's own triangles). 0; `-1` a half
size outside 1 to 5000 or a number that is not finite; `-2` off the field and in the bare
test arena, whose collision takes no shapes (every room of a world does); `-3` past 16
boxes for one mod. `solid_clear` takes a box away: 0, or `-2` when the mod has none under
that key. Each box made and taken away is in the log (`mod_solid_box`,
`mod_solid_clear`). SDK: `room::solid_box(key, centre, half, yaw)`,
`room::solid_clear(key) -> bool`.

### `exit_block(index, on) -> i32` — 1.18
Shuts (`on` 1) or opens again (0) the exit at `index` of `exit_state`'s list, **and every
other exit of the room that leads to the same world and area**: the game shuts exits by
where they lead, as it does for the story's own closed doors. Sora walks into a shut exit
and stays in the room. The game shows no line of its own for it; a kind-45 event says he
is there, once a second, so the mod can show one (`info_show`). An exit the story keeps
shut stays shut whatever a mod asks. 0; `-1` past the last exit; `-2` off the field; `-3`
past 16 places shut by one mod. SDK: `room::block_exit(index, on)`.

### `room_fog_set(r, g, b: i32, near, far, min, max: f32) -> i32`, `room_fog_reset()` — 1.18
Changes the room's fog until `room_fog_reset` (or the room is left): its colour (each 0
to 255), where it starts and where it is full (field units from the camera, `far` past
`near`), and the least and the most of it (0 to 255, `max` not below `min`).
`room_fog_get` (World) gives the room's own to start from. 0; `-1` a number out of range,
or least 0 with most 255 and the colour 128 128 128, which the game reads as "no fog" (to
take a room's fog away, put `near` and `far` past everything in view); `-2` in a room
that has no fog of its own: its surfaces were made without fog and take none. A room's
sky and its unfogged layers stay as they are. Each change is in the log
(`mod_room_fog`). SDK: `room::set_fog(world::Fog { .. })`, `room::reset_fog()`.

### `room_tint(r, g, b) -> i32` — 1.18
Tints the whole scene, as the game's own dimming does when a boss darkens the room: the
map, the characters and the fog's colour are each multiplied, red, green and blue from 0
to 255 where 128 leaves it as it is, less darkens and more brightens. `128, 128, 128`
ends it. It multiplies with the game's own tint when one is on. The sky's and effects' own
colours follow the game's rules for its tint. 0; `-1` a number outside 0 to 255; `-2` off
the field. SDK: `room::tint([r, g, b])`.

### `room_light_set(index, rgba, on) -> i32` — 1.18
Changes (`on` 1) one of the sixteen colours that light the room's characters, or gives
the row its own back (`on` 0): `rgba` is the four bytes as `room_light_get` gives them,
red in the lowest byte, 128 being 1. The map itself keeps its baked colours; this is the
light on Sora, the party, the enemies and the people. 0; `-1` a row outside 0 to 15; `-2`
before a room is drawn. SDK: `room::set_light(row, [r, g, b, a])`,
`room::reset_light(row)`.

### `npc_hide(index, on) -> i32`, `chest_hide(index, on) -> i32` — 1.18
Hides (`on` 1) or shows again (0) the person at `index` of `npc_state`'s list, or the
chest at `index` of `chest_state`'s. A hidden person is not drawn, cannot be talked to
and pushes nobody; its own routine goes on unseen (it still walks its route and a zone
still brings it and takes it away), and `npc_state` shows flag 4. A hidden chest is not
drawn and cannot be opened; what it holds and whether the save has it opened do not
change, and it is back at the next visit. 0; `-1` past the last; `-2` off the field;
`-3` past 64 of each for one mod. SDK: `room::hide_npc(index, on)`,
`room::hide_chest(index, on)`.

---

## Several mods at once

Mods run in the order of the Mods screen's list, each in its own sandbox. No mod can call
or message another, but they share one Sora, one room and one screen. What happens when
two ask for the same thing:

| What | Rule |
| --- | --- |
| `control_lock`, `control_block`, `hud_hide` / `hud_hide_game`, `player_hide_weapon`, `mouse_capture`, `text_capture`, `party_manage` | They add up: locked while any mod locks, each blocked button and hidden HUD part of every mod together. A mod cannot free what another holds |
| `camera_set_look` / `camera_set_matrix`, `player_set_pose`, `player_set_position`, `player_set_yaw`, `player_set_hp`, `player_set_mp` | The **last** mod in the order that asked has it; each of them on its own (one mod's camera, another's pose) |
| `deck_party`, the title row (`"title_entry"`) | The **first** mod in the order that asks has it; the others' are not shown |
| HUD draws, textures, clips and voices, the stream, meshes, models, attack volumes, spawns, `save` and `party` changes, bindings, settings, the cache, needs, sockets | Each mod's own: all are carried out, in the mods' order (a later mod's HUD lies over an earlier one's; `save` changes of a later mod are applied after an earlier one's). Ids, handles and attack keys are the mod's own and never clash. The caps are per mod, but for enemies alive (24 together), model names and motions (64 each together) |
| Events | Every mod gets its own copy of every event |
| Changes to enemies (`enemy_set_hp`, `enemy_move`, `enemy_remove`, 1.13), `effect_play`, `pad_rumble` | All are carried out, in the mods' order: two mods that set one enemy's HP leave the later mod's value. Rumbles add up on the pad |
| `settings_set` (1.13) | A mod's own options only |
| Talk windows (`talk_show`, `talk_choice`, 1.15) | One window on the screen: the **first** mod in the order that asks has it, and a mod that asks while another's window (or a talk of the game's) is up gets event 26 with b = −2. Each mod closes only its own |
| The information bar (`info_show` kind 0, 1.15) | One line shows: a later line replaces the one showing, a mod's or the game's, and the mod whose line went is told (event 27, b = 1). "Obtained" lines (kind 1) queue, all are shown |
| Prompts (`prompt_set`, 1.15) | Each mod's own, keys never clash; where two overlap the game's scoring offers one (the nearer and better faced) and only its mod hears the press |
| `enemy_attack_sphere` (1.15) | Each mod's own, all are carried out; a key is the mod's own, so two mods' volumes are two attacks |
| The save's own data (`save_data_*`, 1.15) | Each mod's own block; no mod reads another's |
| `cutscene_play`, `cutscene_play_made` (1.15) | One scene at a time: the **first** mod in the order that asks in a tick has it, the others' asks are refused (event 31, a = 2). Every mod hears the start and the end |
| Sora's commands (`player_attack`, `player_cast`, `player_use_item`, `drive_change`, `deck_command`, 1.16) | One of each kind a tick: the **last** mod in the order that asked has it; different kinds from different mods all go to the game, which takes what Sora can do. `reaction_take` from any mod takes the one offer |
| `damage_scale`, `player_tune` (1.16) | They **multiply**: two mods at 50 % leave 25 % |
| `ability_grant` (1.16) | They add up: Sora has every ability any mod holds, each once |
| `player_invulnerable`, `enemy_invulnerable` (1.16) | The longest time asked holds |
| `field_speed` (1.16) | The **slowest** speed any mod holds; each mod's own time runs out on its own |
| `deck_rows` (1.16) | Every mod's rows show, in the mods' order, after the game's own; each mod hears only its own row |
| `deck_attack` (1.16) | The **first** mod in the order that asks has the row |
| `equip` (1.16) | All are carried out, in the mods' order: two mods that fill one slot leave the later mod's item there (the earlier one's goes back to the stock) |
| `mission_start` (1.17) | One mission in a room: the **first** mod in the order that asks while none is there starts its; the others get `-2` from then on |
| `mission_stop` (1.17) | Only the mod that started the mission can drop it |
| `shop_open` (1.17) | The **first** mod in the order that asks in a tick has its shop opened |
| `shop_stock` (1.17) | Every mod's changes are applied to a shop in the mods' order: an item one mod adds and a later mod takes out is not sold; taken out and then added, it is |
| `world_state_set`, `menu_flag_set`, `chest_opened_set`, `puzzle_piece_set`, `synthesis_stock_set` (1.17) | All are carried out, in the mods' order: two mods that set one of them leave the later mod's value |
| `player_exp_add` (1.17) | They add up |
| `form_level_set`, `summon_level_set` (1.17) | The highest level asked is reached (a level never goes down) |
| `enemy_act`, `enemy_motion` (1.18) | All are carried out in the mods' order: the last act or motion asked of an enemy in a tick is the one it is left in |
| `enemy_freeze` (1.18) | An enemy is held while **any** mod's hold on it runs; a mod's 0 lets go only its own |
| `enemy_target` (1.18) | The **first** mod in the order that directs an enemy keeps it |
| `solid_box` (1.18) | Each mod has its own keys and its own boxes; all of them stand in the room together |
| `exit_block`, `npc_hide`, `chest_hide` (1.18) | Shut or hidden while **any** mod asks for it |
| `room_fog_set` (1.18) | The **first** mod in the order that holds a fog has its fog shown |
| `room_tint` (1.18) | The mods' tints multiply |
| `room_light_set` (1.18) | For each row, the **first** mod in the order that holds it |
| `screen_fade`, `screen_flash` (1.19) | Each mod has its own cover; they are drawn one over the other in the mods' order |
| `camera_shake` (1.19) | The **strongest** shake asked in a tick is the one started |
| `hud_layer`, `hud_clip_push` (1.19) | Each mod's own: one mod's layer or clip never cuts or moves another's draws. Within a layer the mods draw in their order |
| `hud_screens` (1.19) | Each mod's own: on a cutscene only the mods that asked are drawn |
| `map_marker` (1.19) | Each mod has its own keys; 64 marks are drawn for all mods together, in the mods' order |
| `model_shadows` (1.19) | Each mod's own models |
| `effect_start`, `effect_start_on` and the changes (1.19) | Each mod has its own files, effects and handles; a mod cannot change another's |
| `video_open` (1.19) | Each mod has its own two videos; their sounds mix |
| `music_stream` (1.19) | As `music_play`: each mod has its own music voice, and they mix |
| `camp_entry` (1.20) | Each mod has its own entry; the camp menu shows the entries of the first **four** mods that have one, in the mods' order, and the rest are not shown. One page is open at a time, and only its mod is told (event 46) |
| `bind`'s Controls page (1.20) | Each mod's own page, in its own settings file. Two mods (or a mod and the game) can be given the same key: both read it |
| `action_state`, `action_sticks`, `clock_now` (1.20) | Reads: every mod gets the same |
| `session`: `travel`, `travel_world_map`, `title_continue`, `debug_menu_allow` | One state for all mods; the last call wins. The debug menu's lock is cleared when the mod that last set it stops |
| `players` and its duels: the slots (`other_show`, `other_ship`, `other_pose`, and `other_body` from 1.20), `enemies_show`, `players_seat`, `players_fall_waits` (1.21), `duel_set`, `duel_speed`, `duel_take`, `duel_refill`, `duel_effect` | One state for all mods; the last call wins, and every mod reads the same (`other_at`, `duel_hits`, `duel_tally`). It is cleared when the mod that last changed it stops, or when no running mod with the `players` permission is left |

A mod that stops (a trap, an overrun, a reload) gives back everything of its own at the
next tick: its locks, hidden parts, camera, pose, row and draws go.

Two mods that both show other players, or both run a duel, write over each other: such
mods are made to run one at a time.

---

## Limits

| Limit | Default | Most (`"limits"` in mod.json) | Past it |
| --- | --- | --- | --- |
| Memory | 256 MiB | 2048 MiB (`memory_mb`) | memory.grow traps: the mod is off |
| Time per tick | 16 ms | 50 ms (`tick_ms`) | the tick is given 250 ms more, once (below); past that it is cut: the mod is off |
| Time of `kh2_init` | 60 s | 300 s (`init_s`) | the mod is off (no extra time) |
| One long tick (`tick_budget`) | — | 5 s, every 60 ticks at most | as a tick |
| Time of `kh2_stop` | 100 ms | — | cut (after a tick's one extension at most); the game goes on closing |
| Cache | 512 MiB | 8192 MiB (`cache_mb`) | `cache_write` returns `-3` |
| Module | 64 MiB | — | not run |

The time is wall-clock time measured to about a millisecond; a slow PC gives a mod less
work per tick. The Mods screen shows each mod's mean tick time.

**A late tick.** The system can take the game's thread away for a moment, so a tick that
runs past its time is given 250 ms more, once, when fewer than 3 of the mod's last 600
ticks needed that; the log says so. A tick still running after the extra time, or late when
3 of the last 600 already were, turns the mod off. An endless loop therefore stops on its
first tick, 250 ms late.

Counts, each for one mod unless said:

| What | Most | Past it |
| --- | --- | --- |
| Log lines | 200 in 60 ticks, 1000 characters each | left out, with one note |
| Events waiting | 256 | the oldest are dropped |
| Bindings | 64 | `-3` |
| HUD | 20,000 vertices and 200 texts (500 characters each, all the text functions together) a tick; 256 of the game's icons and 256 clip rectangles a tick (1.14) | `-3` |
| Textures | 64 (a side over 2048 is `-1`) | `-3` |
| Sound clips | 256 and 64 M samples (a file over 64 MiB for `sound_load` is `-1`) | `-3` |
| Stream | one second queued (48,000 frames) | `stream_push` takes what fits |
| Attack volumes | 16 a tick (a size over 5000 units is `-1`) | `-3` |
| Models drawn | 4 a tick; 4 new model reads and 4 new motion reads asked a tick | `-3`; a read not started answers 0 |
| Model names, motions | 64 each in a session, all mods together | never read |
| A motion's length | 3600 ticks | the rest is not kept |
| Meshes | 32 and 400,000 vertices in all; 32 draws a tick (one mesh over 65,536 vertices or 262,144 indices is `-1`) | `-3` |
| Spawns | 4 a tick; 24 of the mods' enemies alive and 64 enemies in the room, all mods together | `-3`; left out |
| `save` changes | 256 a tick | `-3` |
| `party` changes | 16 a tick; 3 members | `-3` |
| Sockets | 4 (64 sends a tick and 8192 bytes a packet: `-1` past either) | `-3` |
| `duel_effect` | 16 between two field ticks, all mods together | dropped, still 0 |
| Changes to enemies (1.13) | 16 a tick | `-3` |
| `effect_play` (1.13) | 16 a tick | `-3` |
| `pad_rumble` (1.13) | 4 a tick, 600 ticks each | `-3`; `-1` |
| `text_typed` (1.13) | 64 characters a tick | the rest of that tick's typing is lost |
| `prize_drop` (1.14) | 32 a tick; 256 orbs lying in the room | `-3`; left out |
| Voices following (`sound_follow`, 1.14) | 32 a mod | the oldest stops following |
| Touches (1.14) | 16 fingers | the rest are not listed |
| Talk windows (1.15) | one a mod; 1024 bytes of text, 4 rows of 64 bytes | `-3`; `-1` |
| `info_show` (1.15) | 4 lines a tick, 120 bytes each | `-3`; `-1` |
| Prompts (1.15) | 16 standing, a label of 40 bytes, a size of 5000 units | `-3`; `-1` |
| `enemy_attack_sphere` (1.15) | 16 volumes a tick (a size over 5000 units, a power over 999: `-1`) | `-3` |
| The save's own data (1.15) | 65,536 bytes a mod | `save_data_write` returns `-3` |
| Cutscenes (1.15) | one ask a tick | `-3` |
| Sora's commands (1.16) | one of each kind a tick | a second call of a kind replaces the first |
| `damage_scale` (1.16) | 0 to 1000 percent | `-1` |
| `player_tune` (1.16) | 10 to 500 percent | `-1` |
| `ability_grant` (1.16) | 32 abilities held a mod | `-3` |
| `player_invulnerable`, `enemy_invulnerable` (1.16) | 600 ticks a call; 16 enemies a tick | `-1`; `-3` |
| `field_speed` (1.16) | 600 ticks of slow motion (10 to 100 percent), 60 ticks of a stop | `-1` |
| `deck_rows`, `deck_attack` (1.16) | 4 rows a list a mod, 40 bytes a row or label | `-3` |
| `mission_start` (1.17) | one ask a tick; a name of 32 bytes | `-3`; `-1` |
| `shop_stock` (1.17) | 64 changes held a mod | `-3` |
| `synthesis_stock_set` (1.17) | 0 to 999 | `-1` |
| `player_exp_add` (1.17) | 1 to 9,999,999 a call | `-1` |
| `form_level_set`, `summon_level_set` (1.17) | level 1 to 7 | `-1` |
| The `save` group's changes of 1.17 | counted with the group's 256 changes a tick | `-3` |
| `enemy_act`, `enemy_motion` (1.18) | counted with the 16 changes to enemies a tick | `-3` |
| `enemy_freeze` (1.18) | 600 ticks a call; 16 enemies asked about a tick | `-1`; `-3` |
| `enemy_target` (1.18) | 16 enemies directed a mod | `-3` |
| `solid_box` (1.18) | 16 boxes a mod; half sizes 1 to 5000 | `-3`; `-1` |
| `exit_block` (1.18) | 16 places shut a mod | `-3` |
| `npc_hide`, `chest_hide` (1.18) | 64 of each a mod | `-3` |
| `screen_fade`, `screen_flash` (1.19) | 600 ticks | `-1` |
| `camera_shake` (1.19) | strength 0 to 100; 1 to 600 ticks | `-1` |
| `hud_clip_push` (1.19) | 16 deep; counted with the 256 clips a tick | `-3` |
| `hud_layer` (1.19) | 256 changes a tick | `-3` |
| `map_marker` (1.19) | 32 marks a mod; 64 drawn for all mods | `-3`; the rest are not drawn |
| `effect_file`, `effect_asset` (1.19) | 16 files a mod; a name of 64 bytes; a file of the mod's 16 MiB | `-3`; `-1`; `-5` |
| `effect_start`, `effect_start_on` (1.19) | 32 effects running a mod; 16 started a tick | `-3` |
| `effect_move` and the other changes (1.19) | 256 a tick; scale 0.01 to 100; a fade of 600 ticks | `-3`; `-1` |
| `video_open`, `video_open_game` (1.19) | 2 videos a mod; a file of 64 MiB; a game movie's name 32 bytes | `-3`; `-5`; `-1` |
| `music_stream` (1.19) | a file of 64 MiB; a fade of 600 ticks | `-5`; `-1` |
| `model_asset_clip` (1.19) | clips 0 to 255 | `-1` |
| `camp_entry` (1.20) | one entry a mod; a label of 12 characters, a help line of 48; four mods' entries shown | `-1`; the rest are not shown |
| `bind`'s Controls pages (1.20) | 16 actions a page: the 64 bindings make at most four pages, beside the mod's own 8 settings pages | (`bind` gives `-3` past 64) |
| One of the mod's own files (`assets/`, 1.13) | 64 MiB, and no more than the mod's memory limit; a path of 260 bytes | `asset_read` returns `-3`; `-1` |
| A picture file (`texture_load`, `texture_asset`, 1.13) | 16 MiB and 2048 a side | `-3` (`-1` from `texture_load` for a `len` over 16 MiB) |
| One cache or needs call | 64 MiB | `-1` |

---

## Not in v1

What the host API does not offer. Each would come as new functions in a later minor
version (the marks on this page say what has come so far):

- **The network beyond the player's own.** `net` (1.6) is UDP over IPv4 to local-network
  addresses only (the private ranges, link-local, loopback and broadcast, and from 1.21 the
  addresses of a VPN this PC is on; 4 sockets, 8192 bytes a packet, 64 sends a tick). No TCP,
  no names, no IPv6 and no internet: by design, so a mod cannot reach a server or report on
  the player.
- **Talk between mods.** A mod reaches no other mod, by design. (They do share the game:
  see Several mods at once.)
- **Other programs, files and the clock.** No program is run, no file is read or written
  outside the mod's cache, the files chosen for its `needs` and its own `assets/` folder
  (read only, 1.13). (The wall clock came with 1.20, `clock_now`; there is no timer or
  alarm: a mod counts ticks.)
- **Sora made to act.** A mod poses him (`player_set_pose`, with the game's own motions
  from `model_motion_bones`, 1.12), moves him and sets his HP and MP, but cannot start one
  of the game's own actions: an attack with its hit windows, a spell, an item, a Drive
  form, a reaction command.
- **Other things in the room.** Of the game's own objects a mod brings in enemies and
  prize orbs (`spawn`); people and chests are read only (`world`, 1.14), and party
  members' actions and AI are the game's (`party`, 1.4, decides who stands in the field).
- **More of the models.** A shown model plays one motion (`model_play`,
  `model_asset_play`) or the pose the mod gives, so a mod blends two motions itself from
  `model_motion_bones`. No shadows under a mod's meshes and models. (Hanging one on a
  bone: the SDK's `player::bone_world`, 1.13.)
- **More of the HUD.** Clip rectangles do not nest (one at a time, `hud_clip`, 1.14); the
  game's font and icons are drawn in the field only; the command menu's own pictures have
  no numbers a mod can name.
- **More of the input.** (Before 1.20 `bind` had no rebinding screen; from 1.20 it has
  the Controls page.) The game's own bindings cannot be read or changed by a mod:
  `action_state` says what was pressed, not which key it was on.
- **More of the sound.** Formats other than .wav and .ogg (a mod decodes those itself and
  hands `sound_create` or `stream_push` the samples); the game's music cannot be read
  (it can be held and replaced, 1.14).
- **More of the game's state.** Setting a Drive form's level or the summons' level, a
  party member's level, placing or removing the room's people and chests.
- **Menus and saves.** Before 1.20, no menu or camp page of the mod's own beyond its
  settings pages (`settings`) and its command in the Party row (`deck_party`, 1.10);
  from 1.20 a mod has one entry in the camp menu with a page it draws (`camp_entry`). Save files
  themselves are out of reach (the progress in them is `save`).
- **A free-text option on a settings page.** Every setting is a whole number from the
  file it is kept in to the camp page that changes it, the camp menu has no screen to type
  on, and a player on a pad or a phone could not fill one in. A mod that wants text takes
  it itself (`text_typed`, 1.13, in a box it draws) and keeps it in its cache folder.
- **More of the talk window and the prompts (1.15).** A mod's talk window is the plain
  one: no speaker's name plate, no portrait, no voice with a line, no window at a person's
  head. A prompt's command is always the mod's label on Triangle; it does not start one of
  the game's own reaction commands. `enemy_attack_sphere`'s volume has no attacker for a
  reflected hit to turn on: Sora's Reflect and a guard stop it but send nothing back.
- **The mod's data inside the slot file (1.15).** `save_data` is kept beside the slots,
  not in them; one block of 64 KiB a mod, no second block and no per-slot reads of a save
  that is not loaded.
- **More of the cutscenes (1.15).** A scene is played whole on the cutscene screen and the
  room comes back after it: a mod cannot run one over the live room, step it, or change
  it as it plays, and nothing of a mod is drawn over it.
- **More of Sora's commands (1.16).** A mod asks and the game decides: there is no call
  that forces a spell with no MP, a Drive with no gauge or a command in the middle of
  another, and no call that says in the same tick whether the ask was carried out (the
  game's events say it, some ticks later). A limit of Limit Form, a summon's own
  commands and a party member's commands are not asked from code. `player_attack` starts
  one swing; it does not walk a combo on by itself.
- **One hit changed or cancelled as it lands (1.16).** The game works a hit out and
  lands it in one step, in several places for the several kinds of fighters, and a mod's
  tick is not run in the middle of it. A mod sets the rates and the times ahead instead
  (`damage_scale`, `player_invulnerable`, `enemy_invulnerable`). Also not in: a rate for
  one enemy alone, a change of a hit's reaction or element, and a hit a mod turns into a
  miss after reading it.
- **Gravity, and more of the movement (1.16).** `player_tune` has speed, jump height and
  the fastest fall. Gravity is one constant inside the closed-form jump arcs the rewrite
  takes from the game and is shared by every fighter and orb: changing it for Sora alone
  would take a second arc and is left out rather than faked. Glide's, Aerial Dodge's and
  the dodge roll's own speeds are the game's.
- **More of the command menu (1.16).** A mod's rows are plain rows with no MP cost, no
  stock count and no dimmed state; they are not put on the L1 shortcuts; the rows of
  Drive, of the second deck's Summon and Limit lists and of Limit Form's list are the
  game's own (the Party row is `deck_party`).
- **More of the missions (1.17).** A mod starts one of the game's missions by name and
  reads its counts and timer; it cannot write a mission of its own, set a count or the
  timer, or end the room's own mission. A mission in a room it was not written for runs
  its script but finds none of its enemies and objects. Missions are not started on the
  world map or in the Gummi Ship.
- **More of the progress (1.17).** Not in: lowering a Drive form's or the summons' level;
  a party member's level (the rewrite's field does not yet read it); the workshop's EXP,
  level and recipe list (read only: the game works them out from what was made); Journal
  entries of a mod's own; prices of a shop's goods (the game's price table is used); an
  item on a shop page it has no page for. A room's chest follows a changed bit when the
  room is next entered, not at once.
- **More of the room and its enemies (1.18).** A mod's solid shapes are boxes: no mesh
  of its own as collision, no slopes but a turned box's, and the map-reading calls
  (`raycast`, `floor_y`, `collision_triangles`) do not see them. The map's own collision
  is not changed or switched off. A person or a chest is hidden, not placed, moved or
  removed: the room's script, the story's flags and the save's chest bits each hold a
  part of one, so a mod builds its own from a model, a prompt and its save data instead.
  A hidden person still walks its route. An exit is shut by where it leads, not one
  doorway of two to the same place, and a mod cannot open an exit the story keeps shut or
  add an exit (`travel`, Session, takes the game to a room). Enemies with no script (the
  test room's Shadow, the hand-made stand-ins) take no `enemy_act` or `enemy_motion`.
  An enemy is turned on a party member or left to the game, not on another enemy or a
  point. The room's light is its sixteen-colour table, its fog and one tint: there are no
  lights of a mod's own to place, the map's baked colours and its point lights are not
  changed, and a room without fog cannot be given one. The sky and the clear colour are
  not changed.
- **More of pictures and sound (1.19).** A shadow is cast only by a model that has the
  game's shadow model: a `.glb` model and a mesh cast none, and no shadow is made from a
  model's own shape. A glTF clip moves a skin only (no node-only animation, no morph
  targets). The game's own font and icons (`hud_game_text`,
  `hud_icon`) are still drawn in the field only: the title screen and the other screens
  do not load them, so use the mod's own font there. A video is MP4 with H.264 and AAC
  on Windows; on other systems it opens as failed, and there is no seeking, pausing or
  speed. A video's sound is not placed in the room. The screen's cover is under the
  game's menus, not over them (layer 2 draws there). `sound_voice_of` speaks for Sora and
  the party in the room; an enemy's, a boss's or a townsperson's lines are not opened by
  it (`sound_game_id` plays what the field has loaded). An effect is started from a file
  by its element number: there is no table of names for the game's elements, and an
  effect bound to a character ends by the game's rules for it. Effects are not played on
  the screens outside the field. Streamed music is Ogg Vorbis only (no MP3, no loop
  points inside the file: it loops whole). A mod cannot move or hide single pieces of
  the game's HUD beyond `hud_hide`'s parts; `hud_part_rect` only says where they are.
- **More of 1.20.** A mod's camp page is drawn by the mod: the game gives it none of the
  camp menu's own windows, cursor or sounds as pieces to draw with, and a mod cannot add
  rows to the game's own pages (Items, Status, Config) or a second entry. The entry is on
  the camp menu only: not the title's (that is `title_entry`), the save screen's or a
  shop's. `action_state` has the pad's sixteen buttons as the game means them; it does
  not say which of the game's menus would take a press, and has no "any key". The clock
  has no time zone name and no summer-time rule, only the offset now. **Another player
  as another character** is `other_body` and the mod's own drawing: the game has no
  playable kit (motions for every action, hit shapes, effects) for anyone but Sora and
  his forms, so it cannot swap the character itself; his blows, the shapes that hit him
  and his sounds stay Sora's whatever is drawn. A mod written in another language than
  Rust gets declarations only (`modding/c/kh2mod.h`): no wrappers, no checks.
- **Off the field.** Models, meshes and control work in the field only, and nothing of a
  mod is drawn or played in cutscenes, the ending, the Gummi Ship and the launcher (the
  title screen and the world map draw a mod's HUD and play its sound).

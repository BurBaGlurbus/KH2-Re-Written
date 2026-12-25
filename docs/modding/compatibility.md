<h1 align="center">Compatibility and versioning</h1>

<p align="center">
  <b>What keeps a mod loading after the game changes.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <a href="testing.md">Testing</a> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [The mod format (`format_version`)](#the-mod-format-format_version)
- [Code mods: the host API version (`api`)](#code-mods-the-host-api-version-api)
- [OpenKH mods (`mod.yml`)](#openkh-mods-modyml)
- [PC patches (`.kh2pcpatch`)](#pc-patches-kh2pcpatch)
- [Checking that mods still load](#checking-that-mods-still-load)
- [What can still break a mod](#what-can-still-break-a-mod)

</details>

A mod made today should keep loading after the game changes. This page says how each
kind of mod is versioned, what the game does with an older or a newer one, and the rules
the game (and Mythril Studio) keep so that holds.

| Format | Where it is | Version field | Current | Oldest read | Defined in |
| --- | --- | --- | --- | --- | --- |
| Mod format: `mod.json` with `files/`, `create/`, `assets/` and a code mod's module. The same for a mod folder, a `.kh2mod` and a Mythril Studio `.mspproj` | `mod.json` | `"format_version"` (left out: 1) | **1** | 1 | `source/data/src/mod_format.rs` |
| Code mod host API | `mod.json` | `"api"` (`1`, `"1.0"`, `"1.12"`) | **1.22** | 1.0 | `source/code_mods/src/spec.rs` (`HOST_API`) and `modding/sdk` (`API_MAJOR`, `API_MINOR`) |
| OpenKH mods | `mod.yml` | none (OpenKH's own format) | OpenKH patcher, commit `41ac7b5f` | — | `source/main/src/mods/openkh.rs` |
| KHPCPatchManager patches | `.kh2pcpatch` | none (that tool's format) | — | — | `source/main/src/mods/pcpatch.rs` |

## The mod format (`format_version`)

A mod of this game is one folder: `mod.json`, the `files/` it puts in place of the game's,
the `create/` recipes Mythril Studio writes, the `assets/` folder of its own new files, and
a code mod's `.wasm`. Handed out it is a
`.kh2mod` (a ZIP of that folder); in Mythril Studio it is a `.mspproj` (the same ZIP, with
the Studio's save points kept under a dot name, which exports leave out). All three are one
format with one version, written in `mod.json`:

```json
{
  "format_version": 1,
  "name": "My Mod",
  ...
}
```

What the game does with it:

- **No `format_version`**: the mod is format 1, the format every mod had before the field
  existed. Every mod made before 2026-11-27 is read exactly as before.
- **An older format** (once there is more than one): brought up to the current format as it
  is read, one step a version. The steps are in one place, `migrate_manifest` and
  `migrate_recipe` in `source/data/src/mod_format.rs`; Mythril Studio uses the same
  functions, so the game and the Studio never disagree on what an old mod means.
- **A newer format** than the build reads: the mod is refused whole and the Mods screen
  says *"This mod needs a newer Kingdom Hearts II Re:Written (mod format N; this build
  reads format M)."* It is never half read. Mythril Studio refuses to open such a project
  for the same reason (saving it would drop what it does not understand).
- **Older than the oldest read** (`OLDEST_MOD_FORMAT`): refused with a message that the mod
  is too old for this build. Nothing is dropped while a migration step can still be
  written for it; today the oldest is 1, so nothing is refused for age.
- **`format_version` that is not a whole number of 1 or more**: refused, with what was
  written and what is expected.
- **Keys the game does not know**: ignored. A mod made for a newer game whose format did
  not change, or one with notes of its own, loads. Mythril Studio keeps such keys when it
  saves a `mod.json`. The Studio's own keys (below) are of this kind.

Version 1 is `name`, `author`, `version`, `description`, `logo`, `enabled_by_default`, the
code mod keys (`code`, `api`, `license`, `source`, `permissions`, `needs`, `limits`,
`settings`, `title_entry`), the
`files/` layout (`files/<game path>`, `files/remastered/<game path>/<picture>`), the
`create/` recipes (`attacks`, `magic`, `items`, `text`, `enemies`, `characters`, tables;
and, added to format 1 with host API 1.20's game, `synthesis`, `puzzles`, `journal`,
`gummi` and `scripts`, see [recipes.md](recipes.md): an older game leaves those folders
alone, so their changes do not happen there)
and the `assets/` folder (`assets/images`, `assets/sounds`, `assets/models`,
`assets/fonts`, `assets/data`).

`assets/` came later than the rest and is an addition to format 1, not a new format: a mod without the folder loads as before, and a game from before it leaves the folder alone. Nothing has to move into it. `mod.json` and the `create/` recipes name a mod's own files by their path from the top of the mod, so a file kept elsewhere (`models/sword.glb`, `logo.png`) goes on working, and one kept under `assets/` is named with that in front (`assets/models/sword.glb`).

Only a code mod that reads its assets through the host API needs a newer game: it asks for `"api": "1.14"`. [mod.schema.json](mod.schema.json) lists every key.

### Keys the game keeps but does not use

Mythril Studio writes five keys for its Share page (`STUDIO_KEYS` in
`source/data/src/mod_format.rs`). The game reads one of them, `dependencies` (from host
API 1.20's game on); of the other four it shows nothing on the Mods screen and checks
nothing. It fetches nothing for any of them. They are for the Studio and for mod sites,
and the Studio keeps them when it saves.

| Key | What it holds | What the game does with it |
| --- | --- | --- |
| `screenshots` | Pictures inside the mod, by path | Nothing. The Mods screen shows only `logo`. |
| `tags` | Words a mod site sorts by | Nothing. |
| `dependencies` | Other mods this one needs: each a name as text, or `{"id": ..., "version": ...}` with the lowest version that will do | The mod is put after the mods it needs in the mods' order (its code starts after theirs, and its files and edits stand over theirs), and the Mods screen lists them and says which is not installed, is turned off or is older than asked for. Nothing is fetched and no mod is turned on or off for it: a mod whose needs are not met loads as before. A name is the other mod's file or folder name, with or without `.kh2mod`, or the name its own `mod.json` gives it; capitals do not count. An entry that is neither form is left out with a warning. It is an optional key of format 1: a game from before it ignores it. See [mods.md](../mods.md#mods-that-need-other-mods). |
| `visibility` | `public` or `private`, for a mod site | Nothing: a private mod in the mods folder loads like any other. |
| `changelog` | Change notes, newest first (`version`, `note`) | Nothing. The Mods screen shows only `version`. |

### When the format changes

The mod format version goes up only when something a mod already says would be read
differently: a key renamed or given another meaning, a recipe field changed, the folder
layout changed. Adding a new optional key does **not** need a new version: older mods do
not have it, and older games ignore it.

For a change that does need one:

1. Raise `MOD_FORMAT` in `source/data/src/mod_format.rs`.
2. Add the step from the version before to `migrate_manifest` (keys of `mod.json`) and, if
   recipes changed, to `migrate_recipe`. A step changes only what that version changed.
3. Keep `OLDEST_MOD_FORMAT` where it is unless a step truly cannot be written.
4. Add a sample in the old format under `modding/samples/load/` and run the check below.
5. Update this page's table.

## Code mods: the host API version (`api`)

The host API (the functions of module `kh2` a code mod imports) has a version
`major.minor`. The game's own is `HOST_API` in `source/code_mods/src/spec.rs`; every
message about a mod's version names it, and so does the log when a mod is refused. Each
minor version only added (1.1 added `settings_get`, `settings_text`, the
`settings` group, `mod.json` `"settings"`, `mouse_delta` and `mouse_capture`; 1.2 added
`mesh_create`, `mesh_update`, `mesh_delete` and `mesh_show`, a mod's own meshes; 1.3's
additions are listed in [api-reference.md](api-reference.md), each marked "1.3"; 1.4
added the `party` group: `party_manage`, the party reads, `party_join`, `party_remove`,
`party_out`, `party_call` and events 8 to 11; 1.5 added the title row: `mod.json`
`"title_entry"`, event 12 and `title_release`; 1.6 added the `net` group (UDP packets on
the player's own network only), the `session` group (`title_continue`, `travel`,
`travel_world_map`, `debug_menu_allow`) and `model_pose`; 1.7 added the `players` group
(other players' Soras and Gummi ships) and `area_entrance`; 1.8 added `world_find`,
`enemy_spawn_dummy`, event 13 (a made world's talk ended) and made files under the cache's
`made/` folder; 1.9 added the duel, `duel_set`, `duel_hits`, `duel_take`, `duel_tally`
and `duel_refill`, and six game sound names; 1.10 added `deck_party` (a mod's own command
in the second deck's Party row, event 14) and `other_pose` (another player's Sora drawn in
the mod's pose); 1.11 added `duel_speed` and `duel_effect`, and in a duel every other attack
of a Sora's side strikes the others too and a restarted duel counts from 0; 1.12 added
`model_motion_ticks` and `model_motion_bones` (a model's motion by name, a slot or one of
its event motions, as bones for `player_set_pose` and `other_pose`), `sound_game_id` and
`sound_voice` (a game sound by id, one of Sora's battle voice lines); 1.13's additions
are marked "1.13" in [api-reference.md](api-reference.md); 1.14 added the mod's own
models (`model_asset` and its draws: a `.glb`, or the game's `.mdlx` with its `.mset`),
its own fonts (`font_asset`, `hud_text_font`, `hud_text_font_size`), a texture of the
mod's on a model it shows (`model_texture`, `model_asset_texture`), music
(`music_play`, `music_play_game`, `music_stop`, `music_pause`, `game_music_hold`), and
on the HUD the game's own font (`hud_game_text`, `hud_game_text_size`), its icons
(`hud_icon`, `hud_pad_icon`, `hud_pad_kind`, `item_icon`) and a clip rectangle
(`hud_clip`, `hud_clip_clear`), and of the game's state each spell's level and its
setter, the Drive forms' and the summons' levels (`magic_level`, `magic_level_set`,
`form_state`, `summon_state`), a party member's numbers, HP and MP (`party_stats`,
`party_set_hp`, `party_set_mp`), the room's people, chests and prizes (`npc_count`,
`npc_state`, `npc_name`, `chest_count`, `chest_state`, `prize_count`, `prize_state`), a
dropped prize orb (`prize_drop`), a playing sound moved or following something
(`sound_move`, `sound_follow`), the fingers on a touch screen (`touch_count`,
`touch_state`), one version number for the bytes games exchange (`players_version`), and
events 23 to 25 (a save made, a talk begun, a menu up or away); 1.15 added the game's talk
window and choice rows with a mod's text (`talk_show`, `talk_choice`, `talk_close`), a line
on the information bar or among the "Obtained" lines (`info_show`), Triangle prompts at
places of the mod's (`prompt_set`, `prompt_clear`), volumes that strike Sora and the party
as an enemy's do (`enemy_attack_sphere`), bytes of the mod's own kept with the save
(`save_data_size`, `save_data_read`, `save_data_write`), cutscenes played from code
(`cutscene_play`, `cutscene_play_made`), and events 26 to 31 (a talk window closed, a
line gone, a prompt taken, a save loaded, a new game, a cutscene begun or ended); 1.16
added Sora's own commands asked from code (`player_attack`, `player_cast`,
`player_use_item`, `drive_change`, `deck_command_count`, `deck_command_get`,
`deck_command`, `reaction_take`), what he wears (`equip`), rates and times for hits
(`damage_scale`, `player_invulnerable`, `enemy_invulnerable`), his movement and abilities
held for a time without the save (`player_tune`, `ability_grant`), slow motion and hit
stops in the field (`field_speed`), a mod's rows in the command menu's Magic and Items
lists and its label on the Attack row (`deck_rows`, `deck_attack`), and event 32 (one of
those rows decided); 1.17 added the room's mission read, started and dropped
(`mission_state`, `mission_name`, `mission_start`, `mission_stop`), the shops read,
opened and their goods changed (`shop_count`, `shop_signal`, `shop_goods`, `shop_open`,
`shop_stock`), the world map's worlds (`world_state`, `world_state_set`), the Journal's
menu flags (`menu_flag`, `menu_flag_set`), chests (`chest_bit`, `chest_opened`,
`chest_opened_set`), puzzle pieces (`puzzle_piece`, `puzzle_piece_set`), the Moogle
workshop (`synthesis_state`, `synthesis_stock`, `synthesis_stock_set`), EXP and levels
through the game's own level-up (`player_exp_add`, `form_level_set`, `summon_level_set`),
and events 33 to 44 (an enemy appeared, a prize taken, EXP, munny, a party member down,
game over, a door, a summon, a limit, an ability learned, an item obtained, a mission);
1.18 added an enemy's acts read and started, a motion played, an enemy held still and
turned on a party member (`enemy_act_count`, `enemy_act_name`, `enemy_act`,
`enemy_motion`, `enemy_freeze`, `enemy_target`), the room's exits, fog and light table
read (`exit_count`, `exit_state`, `room_fog_get`, `room_light_get`), a new permission
group `room` for what changes the room during a visit (`solid_box`, `solid_clear`,
`exit_block`, `room_fog_set`, `room_fog_reset`, `room_tint`, `room_light_set`,
`npc_hide`, `chest_hide`), and event 45 (Sora at an exit a mod keeps shut);
1.19 added the player's language and volumes (`language`, `volume_get`), a voice still
sounding and the party's voice lines (`sound_playing`, `sound_voice_of`), music streamed
from an Ogg Vorbis file (`music_stream`), a cover over the screen and a camera shake
(`screen_fade`, `screen_flash`, `camera_shake`), HUD layers, a clip stack, the mod's HUD
on cutscenes, the ending and the Gummi Ship, where the game's HUD parts are, and marks on
the navigation map (`hud_layer`, `hud_clip_push`, `hud_clip_pop`, `hud_screens`,
`hud_part_rect`, `map_marker`, `map_marker_clear`), video on a texture (`video_open`,
`video_open_game`, `video_texture`, `video_state`, `video_close`), shadows under the
models a mod shows and the clips inside its glTF models (`model_shadows`,
`model_asset_clip_count`, `model_asset_clip_ticks`, `model_asset_clip`), and effects
started from the game's effect files or the mod's own (`effect_file`, `effect_asset`,
`effect_file_state`, `effect_element`, `effect_start`, `effect_start_on`, `effect_move`,
`effect_face`, `effect_scale`, `effect_colour`, `effect_stop`, `effect_alive`);
1.20 added the game's own actions whatever the device and bindings (`action_state`,
`action_sticks`), the wall clock (`clock_now`), a Controls page in the camp menu for
every `bind` with the inputs the player chose (`binding_inputs`), an entry of the mod's
own in the camp menu with a page it draws (`camp_entry`, `camp_page_state`,
`camp_page_close`, and event 46), and another player's body left for the mod to draw
(`other_body`); 1.21 added, for a party that goes on together, a fallen Sora who waits for
the others in another room (`players_fall_waits`), a room entered by its programs
(`travel_program`, `area_programs`), a travel taken back (`travel_cancel`), whether the
field plays the story (`story_on`), and `net` between PCs on one VPN (`net_vpn_ip`); 1.22
added a mod's text box that takes the keyboard and the pads' buttons from the game (`text_capture`)).
A mod says the version it was
made for in `mod.json`:

```json
"api": 1          // the same as "1.0": a mod that uses only what 1.0 had
"api": "1.12"     // a mod that uses something added in 1.12
```

**Which number to write.** Write the minor version of the newest thing the mod uses: the
[API reference](api-reference.md) marks each function, event and `mod.json` key added
after 1.0 with its version, and `kh2mod::API` is the newest the SDK knows. `1` is right
only for a mod that uses nothing newer than 1.0 (the template and the `hud-counter` and `stamina`
examples are such mods; `api-tour` says `"1.22"`). Naming too low a version does not stop a mod on this game, since the game runs
any mod whose functions it has, but:

- `mod_compat_check` (below) warns, naming each function newer than the `"api"` written;
- a player on an older game sees no warning that the mod was made for a newer one: the
  mod is refused only when it is linked, with the first missing function named, where
  the right `"api"` would have said "made for host API 1.12, newer than this game's";
- a mod that says less than `"1.3"` is ticked only on field ticks, so it never sees the
  title screen, the world map or a loading screen, whatever functions it uses.

Write a minor version as text (`"1.2"`); a number with a fraction (`1.2`) is read too, but
`1.10` as a number is 1.1, so the game warns about it. The SDK (`modding/sdk`) has the
version it was built against in `kh2mod::API_MAJOR`, `kh2mod::API_MINOR` and `kh2mod::API`,
and its `export_mod!` exports it from the module as `kh2_api`, so the game checks the
module itself as well as `mod.json`.

The game runs a mod when the **major versions are the same** and **every function the
mod imports is in the game** (below). A mod made for a newer minor than the game's (its
`mod.json` `"api"`, or the SDK's `kh2_api`) is not refused for that alone: a mod built
with a newer SDK that still uses only older functions runs, and the Mods screen warns
that it was made for a newer API. Otherwise the mod's files still load and its code does
not run, and the Mods screen says why:

- a function it uses that the game lacks (below).
- made for a newer major version: *"This mod needs a newer Kingdom Hearts II
  Re:Written: it was made for host API 2.0, and this build has 1.22. Update the game."*
  (the last number is the game's own)
- made for an older major version: the mod must be rebuilt with the newer SDK.

A newer minor's `mod.json` key that an older game does not know is left out with a
warning, as other unknown keys are.

Before a module is started, every import is checked:

- a function the game does not have is named: *"It uses the host function
  "some_new_function" (and 2 more: ...), which this game's host API 1.22 does not have.
  The mod was made for a newer Kingdom Hearts II Re:Written (update the game), or the
  name is misspelt."* This is never a WebAssembly link error.
- a function imported with other arguments or results than the game's is named, with both
  signatures written out.
- a function of a permission group `mod.json` does not list is named, with its group.
- an unknown permission group in `"permissions"` is a warning, not a failure (it is a
  group of a newer game).

### The stability rules

These are what make a code mod built today run on every later 1.x game:

1. **Never remove or change a host function within a major version.** Its name, its
   arguments, its result and what it does stay. A function that needs to change gets a new
   function under a new name (`player_hp2`, `camera_set_ex`), and the old one stays.
2. **Each addition raises the minor version.** A new function, event kind, permission
   group or `mod.json` key is added under a new name and comes with `HOST_API.minor + 1`
   (`source/code_mods/src/spec.rs`), its entry in `api::ADDED` with that minor
   (`source/code_mods/src/api.rs`), the SDK's `API_MINOR`, the [API
   reference](api-reference.md) and this page.
3. **Deprecate before removing.** A function to be retired is marked deprecated in the API
   reference and the SDK (Rust `#[deprecated]`) for at least one minor version, and it
   keeps working; it is removed only in the next major version.
4. **A major version is the last resort**, for a change nothing else can make. It needs a
   new SDK major version, and every code mod must be rebuilt. The game may keep the old
   major's functions linked beside the new ones for as long as that is possible.
5. Return codes, event numbers, key and button numbers and the `Snapshot` units are part of
   the API: they keep their meaning within a major version. New codes and numbers may be
   added; a mod must treat an event kind it does not know as nothing to do.

A function's `since` (`code_mods::since`) gives the version it came in; the compatibility
check below warns when a mod uses a function newer than the `api` it names.

## OpenKH mods (`mod.yml`)

OpenKH Mods Manager mods are read in their own format, as OpenKH's patcher reads them
(`OpenKh.Patcher`, commit `41ac7b5fc542e92aa56b6b9b89973360877a5d96`). They carry no
version, and this game adds none to them: a mod made for OpenKH loads as it is.

The reading is tolerant: an unknown key in `mod.yml` is ignored, and an asset this game
cannot apply is left out with a note on the Mods screen (how many and why), not the whole
mod. Only a `mod.yml` that cannot be read at all, or a mod for another game, is refused.

| OpenKH feature | Here |
| --- | --- |
| `title`, `originalAuthor`, `description`, `icon.png` / `preview.png` | shown on the Mods screen |
| `copy` (also of a `remastered/` picture), `multi` names | applied |
| `binarc` / `bar`: entries replaced or added by name and type, or by index | applied |
| `kh2msg`, in the International encoding | applied |
| `listpatch` (every list type), `synthpatch`, `spawnpoint` | applied |
| `areadatascript`, `bdscript` | applied |
| `imgd`, `imgz`, `fac` (PNG or IMGD sources) | applied |
| a source of `type: internal` | applied (the game's own file in another's place) |
| a method the patcher does not know | applied as `copy`, as OpenKH does |
| `platform: ps2` assets, assets for another `game` | skipped, as OpenKH skips them on PC |
| `collectionOptional` assets | off (collection options are not offered) |
| `dependencies` | looked for in the mods folder by the last part of the repository's name (`author/repo`: a file or folder named `repo`, `repo-main` or `repo-master`); the mod is put after one that is found, and the Mods screen says when it is turned off or was not found; not fetched |
| Japanese and Turkish message text | refused when its file is read (an install without Japanese never reads it) |
| `bbsarc`, `kh1ardresource` (other games' methods) | left out, with a note |
| `raw/` files | left out, with a note |
| `scripts/` (Lua), `dlls/`, `dll/`, `.dll` | never run: left out, with a note |
| YAML anchors, aliases, tags, several documents in one file | not read: the mod is refused with the line named |

## PC patches (`.kh2pcpatch`)

KHPCPatchManager's patches are read as that tool writes them; files for another game in a
patch are counted and left out. They carry no version.

## Checking that mods still load

`mod_compat_check` reads mods as the game does, with no game install and no play, and
prints one line a mod: `OK`, `WARN` (it loads, with notes) or `FAIL`, and why. A folder mod
is also packed as a `.kh2mod` and as a `.mspproj` and read again; a code mod's module is
compiled and linked as the game does, without running it.

```powershell
cargo run -p main --example mod_compat_check --locked
```

With no argument it checks `modding/samples`: under `load/` each sample must load, under
`refuse/` each must be refused (and is `OK` when it is, with the message shown). Give it
other folders or mod files to check those instead, e.g. the game's `mods` folder. It exits
with 1 when anything turned out other than expected. Run it after a change to how mods are
read.

| Sample | Shows |
| --- | --- |
| `load/kh2mod-current` | a data mod in format 1, with a recipe, a Studio key and an unknown key |
| `load/kh2mod-v1-unversioned` | the same written before `format_version`: read as format 1 |
| `load/openkh-mod` | an OpenKH mod with an unknown key, an other-game method and a Lua script: loads with a note |
| `load/code-mod` | a code mod for host API `"1.0"`, exporting `kh2_api` as the SDK does |
| `load/code-mod-v1-integer-api` | a code mod as first written: `"api": 1`, no `kh2_api` |
| `refuse/kh2mod-future-format` | `format_version` 99: refused, a newer game needed |
| `refuse/code-mod-future-api` | `"api": "2.0"`: refused, a newer game needed |
| `refuse/code-mod-missing-import` | imports a function no game has: refused, the function named |
| `refuse/code-mod-wrong-signature` | imports `tick_count` with the wrong result: refused, both signatures shown |

The samples are synthetic: no game data. The code mods' `mod.wasm` files are a few dozen
bytes written by `modding/samples/make_wasm.py` (their text form is in its comments).

## What can still break a mod

- **A game file a mod replaces changes in a Steam update.** A `files/` replacement or an
  OpenKH edit is made against the game's own file; if Square Enix changes that file, the
  mod may no longer fit it. The game falls back to its own file for a replacement it
  cannot read, and says so.
- **Recipes name the game's own attacks, animations and rows** (`"like": "ground-5"`). Those
  names are kept, but a recipe that names a number of the game's own depends on that
  number meaning the same thing.
- **A code mod's behaviour**, not its loading: the API keeps its functions, but a mod that
  relies on the exact timing of the game's own systems (the frame an attack starts, the
  order events arrive in a tick) may act differently after the game's simulation is made
  closer to the original.
- **Mods that rely on a bug** of the rewrite stop working when the bug is fixed.

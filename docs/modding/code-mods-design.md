<h1 align="center">Code mods: design</h1>

<p align="center">
  <b>How code mods work inside the game, and why.</b>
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

- [The three ways to mod](#the-three-ways-to-mod)
- [What a code mod is](#what-a-code-mod-is)
- [mod.json additions](#modjson-additions)
- [Permission groups](#permission-groups)
- [Runtime choice: Wasmtime](#runtime-choice-wasmtime)
- [Limits](#limits)
- [Life of a code mod](#life-of-a-code-mod)
- [The tick](#the-tick)
- [Coordinates and units](#coordinates-and-units)
- [Not in v1](#not-in-v1)

</details>

Status: design for host API v1, written with task T1064 and kept up with each minor
version since. What is not built is listed at the end; the
[API reference](api-reference.md) is the contract.

## The three ways to mod

1. **Mythril Studio**: make attacks, spells, items and enemies in a window, export a
   `.kh2mod`. No programming.
2. **Data mods**: drag a `.kh2mod`, an OpenKH mod or a `.kh2pcpatch` into the mods
   folder. Files, tables, text, scripts the game already reads ([mods.md](../mods.md)).
3. **Code mods** (this design): a `.kh2mod` that also carries a WebAssembly program,
   `mod.wasm`. For experienced modders who want to change how the game plays: new
   movement, new meters, new HUD, a camera of their own, a whole other game's riding
   on Sora.

A code mod is still a `.kh2mod` (a ZIP with `mod.json`), so it can carry `files/`
replacements as well, and its own new pictures, sounds and data under `assets/`, which
its code reads (host API 1.13). It installs and turns on and off the same way.

## What a code mod is

A program compiled to WebAssembly (`wasm32-unknown-unknown`), run by the game inside a
sandbox. The program sees nothing of the computer: no files, no network but the
player's own LAN and a VPN the PC is on (the `net` group, 1.6, never the internet), no other programs, no
clock. It sees only what the game hands it through the **host API**: the
pad and keys, Sora's state, the room's collision, the camera, a HUD canvas, a sound
output, a private cache folder, and files the player chose for it. That is the whole
surface; there is no other way out.

Lua scripts and DLLs inside mods stay never-run. WebAssembly is the only code the game
runs from a mod.

A module may import only module `kh2`, with one exception: the placeholder imports
wasm-bindgen leaves (`__wbindgen_placeholder__`, `__wbindgen_externref_xform__`) when a
crate such as Bevy links it on wasm32. The game gives each a function that only traps, so
those crates load and a mod that actually calls one is turned off.

## mod.json additions

```json
{
  "name": "Stamina",
  "author": "Someone",
  "version": "1.0",
  "description": "Attacks cost stamina.",
  "code": "mod.wasm",
  "api": 1,
  "license": "MIT",
  "source": "https://example.org/stamina",
  "permissions": ["input", "player", "control", "hud"],
  "needs": [
    {
      "id": "skate3",
      "title": "Skate 3 (Xbox 360 disc image)",
      "kind": "file",
      "why": "The riding and its animations are read from your own copy."
    }
  ],
  "limits": { "memory_mb": 256, "tick_ms": 16, "init_s": 60, "cache_mb": 512 }
}
```

| Field | Needed | Meaning |
| --- | --- | --- |
| `code` | for a code mod | Path inside the mod of the WebAssembly module. |
| `api` | yes, with `code` | The host API version the mod was built for: `1` (the same as `"1.0"`) or `"MAJOR.MINOR"` as text, the minor being that of the newest function the mod uses (`"1.12"` for a mod that uses `sound_voice`; the reference marks each function's version). The game's own version is `HOST_API` in `source/code_mods/src/spec.rs`, and its messages name it. A mod with another major version is not run, nor one that uses a function the game lacks (the Mods screen says so). From `"1.3"` the mod is ticked on every screen, not only the field. See [compatibility.md](compatibility.md) for the rules. |
| `license` | no (a rule of the [terms](MOD-TERMS.md), not checked) | SPDX id of the mod's open-source license, e.g. `MIT`, `Apache-2.0`, `GPL-3.0-only`. Shown on the Mods screen. |
| `source` | no (a rule of the terms, not checked) | Where the mod's source code is published. Shown on the Mods screen. |
| `permissions` | yes, with `code` | The host API groups the mod uses. Shown on the Mods screen. A module that imports a function of a group it does not list is not run, with the group named. |
| `needs` | no | Files the player supplies (another game's disc image, say), handed to the mod read-only. The game finds each by itself where a `find` says to look, and otherwise the launcher asks for it as the game starts ([below](#how-a-needed-file-is-chosen)). |
| `limits` | no | Raises the default limits, up to the ceilings below. Shown on the Mods screen. |
| `title_entry` | no (host API 1.5) | A row of the mod's own on the game's title screen, after LOAD, with this label, spelled with the title's own row letters: at most 14 characters of A to Y without F and J, and spaces (lower case reads as capitals); any other label shows no row, with a line in the log. Needs the `input` permission. Choosing it sends the mod event 12 and hands it the title until `title_release`. The row is on the title the launcher starts; once New Game has started the story, that run's title has none. The first mod in the Mods screen's order that is on and has a `title_entry` gets it. See [api-reference.md](api-reference.md#title_release--15). |
| `settings` | no (host API 1.1) | The mod's settings pages, shown as rows of the camp menu's Abilities screen; needs the `settings` permission. The schema is in [api-reference.md](api-reference.md#settings-settings--11). |

The owner's choice (2026-11-27): a missing `license` or `source` does not stop a mod
loading and shows no warning. The open-source and free rule lives in the
[terms](MOD-TERMS.md), the SDK README, the template and the publishing guide.

`needs` entries: `id` (letters, digits, `-`, `_`, up to 40; what the mod asks for),
`title` (what the launcher and the Mods screen show), `kind` (`file` or `folder`), `why`
(one line) and an optional `find`. The mod reads the file by offset and length; it never
learns the path. A mod with `needs` has the `needs` permission whether or not it lists it.

### How a needed file is chosen

1. **Found by the game.** An optional `find` (`steam_app`, `path`, `has`) says where the
   game may find the file or folder by itself: it looks for the Steam app's install in
   every Steam library (Steam's registry entries, the default folders and each library
   `libraryfolders.vdf` lists; for app 2552430, the collection, the game's own folder
   first) and takes `path` inside it when every file of `has` is there. It looks as it
   starts, on Shift+R, and when the mod's title row is chosen. A game older than this
   hint ignores it and asks.
2. **Asked for as the game starts.** For each need of an enabled code mod that was not
   found, chosen or skipped, the launcher asks once, before the code mods start:
   **Locate** or **Skip**. Locate opens File Explorer's picker on Windows; on Linux and
   Android the launcher browses in its own window. The app's folder chosen in place of
   `path` is taken as `path`.
3. **Changed later** in the launcher's Settings (hold Shift as the game starts; a
   phone's launcher opens on it), which has a row for each need.
4. **From a title row.** Choosing a mod's title row when one of its files is still
   missing opens File Explorer's picker before the mod's menu (Windows only); the choice
   reaches the running mod at once.

The Mods screen shows each need's state (the chosen file's name, "skipped", or that the
game asks for it when it starts) and chooses nothing itself: turning on a mod whose files
were not asked for yet offers a restart, and so does Shift+R. A mod started without a
file gets `-4` from `need_size` and `need_read` until it is chosen. The choices are kept
in `mods.json` in the game's data folder (`"needs": { "<mod>": { "<id>": "<path>" } }`),
which can also be written by hand.

## Permission groups

| Group | Functions |
| --- | --- |
| (always, "core") | `api_version`, `log`, `tick_count`, `field_state`, `screen` (1.3), `event_next`, `random_seed`, `tick_budget`, and the game's item names: `item_name`, `item_find`, `item_kind` (1.3); `api_minor`, `game_version` and the mod's own files under `assets/`, read only (1.13); the wall clock (`clock_now`, 1.20) |
| `input` | keys, mouse buttons, motion, pointer and wheel, pad buttons and sticks, named bindings; `title_release` (1.5); each gamepad on its own, rumble and typed text (1.13); the fingers on a touch screen (1.14); the game's own actions and sticks through the player's bindings, and a binding's inputs as the player changed them on its Controls page (1.20) |
| `player` | read Sora's position, facing, speed, HP, MP, action, bones, level, the Keyblade in his hand |
| `control` | lock Sora's control, block game buttons, hide his weapon, set his position, facing and bone pose, set HP and MP; the mod's own command in the deck's Party row (`deck_party`, 1.10) |
| `camera` | read and override the camera; shake it (1.19) |
| `hud` | textures, textured quads and triangles, text, hiding the game's HUD; a text's size before it is drawn, and a texture of a picture file (1.13); the mod's own fonts, the game's font and icons, a clip rectangle (1.14); layers under the game's HUD and over its menus, a clip stack, a cover over the screen, the mod's HUD on cutscenes, the ending and the Gummi Ship, where the game's HUD parts are, marks on the navigation map, and video on a texture (1.19); an entry in the camp menu with a page the mod draws (1.20) |
| `sound` | sound clips, sound files (1.3), a streamed output, the game's own sounds by name (1.3) and by id, and Sora's voice lines (1.12); a clip played at a place in the room (1.13); music of its own or the game's in place of the field's, a playing sound moved or following Sora, an enemy or a party member (1.14); the player's volumes, whether a voice still sounds, the party's voice lines, and music streamed from a file (1.19) |
| `world` | the area's id and name, its collision triangles and ray casts; a world's number by its name (`world_find`, 1.8); the room's people, chests and prizes, read only (1.14); the room's mission and the shops (1.17); its exits, fog and light table (1.18) |
| `enemies` | the room's enemies: position, HP, name; each one's motion and state, and the lock-on target (1.13); the names of its script's acts (1.18) |
| `needs` | read the files the player chose |
| `cache` | the mod's private cache folder |
| `attack` | attack spheres that strike enemies as Sora's own hits (one hit per key) |
| `models` | draw the game's own `obj/` models in the field, read their bounds, play their motions (1.3), pose them (1.6) and read a motion's bones (1.12); make and draw meshes of the mod's own (1.2); play one of the game's system effects at a place (1.13); show the mod's own model files and put its textures on a model (1.14); shadows under them, the clips inside a glTF model, and effects started from the game's effect files or the mod's own (1.19) |
| `settings` | read the values of its own settings pages (`mod.json` `"settings"`), which the player changes in the camp menu's Abilities screen (1.1); set one of them itself (1.13) |
| `save` | read and change the game's progress: munny, items, ability slots, the Drive gauge and story flags (1.3); read Sora's numbers and what he wears, fill the Drive gauge (1.13); read each spell's level, the Drive forms' and the summons' levels, set a spell's level (1.14). The Mods screen warns about it |
| `spawn` | bring the game's own enemies into the room, as fighters or as practice dummies (1.3, 1.8); set an enemy's HP, move it, take out one a mod brought (1.13); drop prize orbs (1.14); start one of an enemy's acts or motions, hold it still, turn it on a party member (1.18) |
| `party` | read the party beside Sora and decide who stands in the field (1.4); read a member's Strength, Magic and Defense, set its HP and MP (1.14) |
| `net` | UDP packets to and from games on the player's own network, or on a VPN this PC is on (1.21), only; never the internet (1.6). The Mods screen warns about it |
| `session` | start from the title, travel to an area or the world map, lock the debug menu, read the entrance the field came in by (1.6, 1.7), read a room's programs and enter one by them, take a travel back, and know a story game from the sandbox (1.21) |
| `players` | show other players' Soras in the room and their Gummi ships on the world map (1.7), and duel them (1.9); one version number for the bytes games exchange (`players_version`, 1.14); another player's body left undrawn for the mod's own (`other_body`, 1.20); a fallen Sora who waits for the others in another room (`players_fall_waits`, 1.21) |
| `room` | change the room Sora is in for the visit: solid boxes of the mod's own, exits shut, people and chests hidden, the fog, the tint and the light on the characters (1.18) |
| `online` | the player's Steam: whether it is on, and the name there (1.22) |

The Mods screen shows each listed group in words ("It may read the keyboard and
controller, ..."). A few functions sit in a group their name does not suggest, and stay
there within major version 1: `title_release` is `input` and `title_continue` is
`session`; `area_id` is `world` and `area_entrance` is `session`; `enemy_get` is
`enemies` and `enemy_spawn` is `spawn`; `deck_party` is `control`; `player_state` is
`players`.

## Runtime choice: Wasmtime

Measured on the owner's PC (task T1064, stage 2) with the old Skate 3 simulation
compiled to WebAssembly, 1200 ticks of pushing on a flat floor:

| Runtime | Mean per 60 Hz tick | p99 | Compile and load |
| --- | --- | --- | --- |
| Native (no sandbox) | 1.20 ms | 1.84 ms | — |
| Wasmtime 50 (Cranelift JIT) | 2.16 ms | 2.9 ms | 1.2 s |
| Wasmtime 50 with epoch interruption (the time limit) | 2.3–2.7 ms | 3.2–4.2 ms | 1.2–1.7 s |
| Wasmtime 50 with fuel metering | 3.97 ms | 11.6 ms | 2.0 s |
| wasmi 2.0.3 (interpreter) | 24.7 ms | 55 ms | 5.3 s |

All runs ended at the same position, to the last digit (the sandbox does not change
results). A 60 FPS frame is 16.7 ms.

- **Wasmtime** is chosen. It runs large mods within a frame, has a memory limit
  (`StoreLimits`), a per-call time limit (epoch interruption), traps for every fault,
  and builds and links for Windows, Linux and Android (aarch64-linux-android checked
  with NDK r28c; not run on a phone yet). One runtime on every platform.
- **wasmi** was the first candidate (small, pure Rust, simple), but at 25 ms a tick it
  cannot run a mod of Skate 3's size at 60 Hz, which is the point of code mods.
- The time limit uses **epoch interruption**, not fuel: one watchdog thread advances
  the engine's epoch every millisecond, and each call into a mod gets a deadline in
  epochs. Fuel costs 80 % more time per tick; epochs about 10–25 %.
- Cost to the build: a test runner with Wasmtime is about 15 MB larger than one with
  wasmi; a clean build compiles Cranelift once (a few minutes), later builds reuse it.
  The runtime sits in its own package (`source/code_mods`) so the game's own crates do
  not rebuild with it.
- Our code keeps `unsafe_code = "forbid"`: Wasmtime's own unsafe code is inside the
  dependency. Compiled modules are not cached to disk, because loading a cached module
  is an `unsafe` call in Wasmtime; each start compiles again (about 1 s for a 4 MB
  module, on a worker thread).

## Limits

| Limit | Default | Ceiling (`limits` in mod.json) |
| --- | --- | --- |
| Memory (`memory_mb`) | 256 MiB | 2048 MiB |
| Time per tick (`tick_ms`) | 16 ms | 50 ms |
| Time for `kh2_init` (`init_s`) | 60 s | 300 s |
| One long tick (`tick_budget`) | asked for by the mod, at most every 60 ticks | 5 s |
| Cache folder (`cache_mb`) | 512 MiB | 8192 MiB |
| Module size | 64 MiB | — |
| HUD draws per tick | 20,000 vertices, 64 textures of up to 2048×2048 | — |
| Log lines | 200 per second of ticks, 1000 characters each | — |

A mod that traps (a crash, a Rust panic, an out-of-bounds access), runs past its time,
or goes past its memory is **turned off for the session**: it gets no more calls, its
hooks are released (Sora's control, the camera, the HUD), the log says why, and the
Mods screen shows it in orange. The game goes on. A mod can never take the game down.
A tick past its time is given 250 ms more, once, while fewer than 3 of its last 600 ticks
needed it (the system can take the game's thread away for a moment); the log says so.
An endless loop still stops on its first tick. [rewrite design]

## Life of a code mod

1. **Start.** As the game starts (`mods::apply_at_start`), each enabled code mod's
   module is read and checked (imports against `permissions`, the API version) and
   compiled on a worker thread.
2. **`kh2_init`.** Runs once on that worker thread, before the first tick, with the
   `init_s` limit. Here a mod binds keys, makes textures and sounds, and prepares data
   (reading a `needs` file, writing its cache). The game does not wait for it.
3. **`kh2_tick`.** 60 times a second on the game's thread, with the `tick_ms` limit.
   The mod reads the tick's snapshot and events and says what it wants changed. A mod
   whose `mod.json` says `"api": "1.3"` or later is ticked on every screen (the title,
   the world map, cutscenes, the Gummi Ship, loading; `screen` says which); a mod made
   for an older version, `"api": 1` included, is ticked only on field ticks, menus over
   the field included, as it always was.
4. **`kh2_stop`.** When the game closes normally, and when Shift+R reads the mods again
   (the running mods end and every enabled one starts afresh in a new sandbox), with a
   100 ms limit. Not called after a trap or overrun.

A mod's state lives for the whole session, across area changes, until the game closes
or Shift+R starts it again. Off the field a mod has input, the mouse, settings, the
cache, needs, logging, the network and the session functions; the field's reads answer
"nothing now", and what belongs to the field (Sora, the camera, models, attacks, the
game's own sounds, `save`, `spawn`) is not done there. The title screen and the world
map draw its HUD and play its sound; the other screens do neither.

## The tick

Each tick, after the pad is read and before Sora moves:

1. The game makes a **snapshot**: input, Sora, camera, area, enemies, events since the
   last tick. Every running mod gets every event, whatever its permissions: events are
   part of the always-on group (a mod with no `enemies` permission still hears that an
   enemy was defeated). Only a title row's event 12 goes to one mod alone. A mod keeps at
   most 256 events it has not taken; the oldest go first.
2. Each code mod's `kh2_tick` runs, in the Mods screen's order. Host functions read the
   snapshot and record **requests**.
3. Requests are applied: control lock and blocked buttons go into this tick's input;
   position and facing are set after Sora's move (a mod has the last word); the pose,
   camera and HUD are applied to every frame until the mod changes them.

Requests that hold until the mod changes them (or stops): the control lock, blocked
buttons, the hidden HUD, the hidden weapon, the held mouse, the camera override, Sora's
bone pose, `party_manage`, and the deck's Party row (`deck_party`). Held for the whole
game rather than one mod: the debug menu's lock (`debug_menu_allow`), this game's seat
(`players_seat`), another player's Sora once shown (until `other_hide`) and his pose
(`other_pose`), and a duel with its rules and speed (`duel_set`, `duel_speed`).

Requests that apply once, on the tick they are made: position, facing, HP, MP, attack
volumes, shown models and meshes, spawned enemies, changes to the save and the party,
`title_release`, `travel` (the last ask waits until the game can go). Sounds, textures
and meshes made are queued and taken by the game. The HUD draw list is replaced by each
tick's list.

### Several code mods at once

Mods start and tick in the Mods screen's order: by file name, with each mod after the mods
it needs (`dependencies` in `mod.json`; see [mods.md](../mods.md#mods-that-need-other-mods)).

- **Add up:** control locks, blocked buttons, hidden HUD parts, the hidden weapon and the
  held mouse (on if any mod asks), attack volumes, shown models and meshes, HUD draws
  (a later mod draws over an earlier one), sounds.
- **The later mod in the list wins:** the camera, Sora's pose, position, facing, HP and
  MP.
- **The first mod in the list wins:** the deck's Party row (`deck_party`) and the title
  row (`title_entry`).
- **Any mod:** `party_manage` is on while any mod asks for it.
- **Shared by all mods, the last call wins:** `session` (`travel`, `title_continue`, the
  debug menu's lock), `players` (the other players shown, the seat, the enemies shown)
  and the duel. The debug menu's lock is cleared when the mod that last set it stops;
  the other players and the duel are cleared when the mod that last changed them stops,
  or when no running mod with the `players` permission is left. Two mods that both
  drive other players or a duel are not meant to run together.
- Each mod has its own textures, meshes, sounds, bindings, sockets, cache and settings;
  there is no way for one mod to talk to another.

## Coordinates and units

- World positions are the field's: **Y up**, X and Z across, in the game's units
  (Sora is about 171 units tall; roughly 1 unit = 1 cm). The same frame Sora's
  position is kept in.
- Facing (yaw) is radians about +Y; yaw 0 faces +Z, and Sora's forward is
  `(sin yaw, 0, cos yaw)`.
- Matrices are 4×4, column-major (16 floats, columns one after another), the glam /
  Bevy convention.
- The HUD canvas is 1280×720 units for the 16:9 picture, (0, 0) top-left, y down. On a
  wider window the canvas widens around the centre (`hud_canvas` gives its extent).
- Sound is 48,000 Hz. Streams are stereo, interleaved, float −1..1.
- Time is in ticks (1/60 s). There is no wall clock.

## Not in v1

Named here so no one looks for them; each would be a later API version:

- Blending two motions of a shown game model in the game (a mod blends the bones itself:
  `model_motion_bones` reads a motion's bones and `model_pose` draws a pose, 1.6 and
  1.12), and shadows under a mod's meshes.
- Starting one of the game's own motions on Sora by name: a mod reads the motion's bones
  (`model_motion_bones`) and poses him (`player_set_pose`); the game's own attacks,
  Drive forms, magic and commands cannot be started by id.
- The game's effects on demand outside a duel (`duel_effect`, 1.11, plays a system
  effect while a duel is on).
- Sound formats other than .wav and .ogg (`sound_load`): a mod decodes those itself
  and hands over samples.
- Running other programs: a mod cannot start a tool (a converter, a decoder) on the
  player's PC.
- Party members' actions and AI (the `party` group, 1.4, reads them and decides who
  stands in the field).
- Menus and the camp, apart from a mod's own settings pages, its title row and the
  deck's Party row; save files themselves (the progress in them is the `save` group,
  1.3).
- A screen that rebinds `bind`'s bindings: a key the player may change is a `key`
  option of a settings page (1.3).
- Models, meshes and control off the field, and drawing or sound in cutscenes, the
  ending and the Gummi Ship: mods are ticked there (1.3, `screen`); the title and the
  world map draw their HUD and play their sound.
- The internet. The `net` group (1.6) is UDP over IPv4 to and from the player's own
  network only: private ranges (10.x, 172.16 to 172.31, 192.168.x), link-local
  (169.254.x), loopback and broadcast; from 1.21 also a VPN's own range (Hamachi 25.x,
  Radmin VPN 26.x, Tailscale 100.64.0.0/10), only while this PC is on that VPN itself. A
  public address, TCP, IPv6 and names (DNS) are not reached, so a mod cannot reach a
  server or report on the player. By design (burba), not a gap.
- Talking between mods: by design (burba, 2026-11-29), not a gap.
- File Explorer's picker on Linux and Android: there the launcher browses for a `needs`
  file in its own window, and a title row does not ask.

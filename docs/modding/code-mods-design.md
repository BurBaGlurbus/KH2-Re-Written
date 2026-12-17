# Code mods: design

Status: design for host API v1, written with task T1064. What is built and what is
not is listed at the end; the [API reference](api-reference.md) is the contract.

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
replacements as well. It installs and turns on and off the same way.

## What a code mod is

A program compiled to WebAssembly (`wasm32-unknown-unknown`), run by the game inside a
sandbox. The program sees nothing of the computer: no files, no network but the
player's own LAN (the `net` group, 1.6, never the internet), no other programs, no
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
| `api` | yes, with `code` | The host API version the mod was built for: `1` (the same as `"1.0"`) or `"MAJOR.MINOR"`. This game offers 1.5. A mod with another major version is not run, nor one that uses a function the game lacks (the Mods screen says so); see [compatibility.md](compatibility.md) for the rules. |
| `license` | no (a rule of the [terms](MOD-TERMS.md), not checked) | SPDX id of the mod's open-source license, e.g. `MIT`, `Apache-2.0`, `GPL-3.0-only`. Shown on the Mods screen. |
| `source` | no (a rule of the terms, not checked) | Where the mod's source code is published. Shown on the Mods screen. |
| `permissions` | yes, with `code` | The host API groups the mod uses. Shown on the Mods screen. A module that imports a function of a group it does not list is not run, with the group named. |
| `needs` | no | Files the player supplies (another game's disc image, say). The launcher asks for each as the game starts (Locate or Skip, before the code mods start; Settings changes it later) and hands it to the mod read-only. |
| `limits` | no | Raises the default limits, up to the ceilings below. Shown on the Mods screen. |
| `title_entry` | no (host API 1.5) | A row of the mod's own on the sandbox title screen, after LOAD, with this label (up to 40 characters, spelled with the title's row letters); needs the `input` permission. Choosing it sends the mod event 12 and hands it the title until `title_release`. See [api-reference.md](api-reference.md#title_release--15). |
| `settings` | no (host API 1.1) | The mod's settings pages, shown as rows of the camp menu's Abilities screen; needs the `settings` permission. The schema is in [api-reference.md](api-reference.md#settings-settings--11). |

The owner's choice (2026-11-27): a missing `license` or `source` does not stop a mod
loading and shows no warning. The open-source and free rule lives in the
[terms](MOD-TERMS.md), the SDK README, the template and the publishing guide.

`needs` entries: `id` (letters, digits, `-`, `_`; what the mod asks for), `title` (what
the Mods screen shows), `kind` (`file` or `folder`), `why` (one line). The player picks
the file with the Mods screen's **Choose file** row; the choice is kept in `mods.json`.
The mod reads it by offset and length; it never learns the path.

An optional `find` (`steam_app`, `path`, `has`) says where the game may find it by
itself: the game looks for the Steam app's install in every Steam library (Steam's
registry entries, the default folders and each library `libraryfolders.vdf` lists; for
app 2552430 the game's own folder first) and takes `path` inside it when every file of
`has` is there. It does so as it starts, on Shift+R, and when the mod's title row is
chosen; only when nothing is found does it ask. A title row whose mod still misses a
file opens File Explorer's picker before the mod's menu; the app's folder chosen in
place of `path` is taken as `path`. A game older than this hint ignores it and asks.

## Permission groups

| Group | Functions |
| --- | --- |
| (always) | `api_version`, `log`, `tick_count`, `field_state`, `event_next`, `random_seed`, `tick_budget` |
| `input` | keys, pad buttons and sticks, named bindings |
| `player` | read Sora's position, facing, speed, HP, MP, action, bones, level |
| `control` | lock Sora's control, block game buttons, set his position, facing and bone pose, set HP and MP |
| `camera` | read and override the camera |
| `hud` | textures, textured quads and triangles, text, hiding the game's HUD |
| `sound` | sound clips and a streamed output |
| `world` | the area's id, its collision triangles and ray casts |
| `enemies` | the room's enemies: position, HP, kind |
| `needs` | read the files the player chose |
| `cache` | the mod's private cache folder |
| `attack` | attack spheres that strike enemies as Sora's own hits (one hit per key) |
| `models` | draw the game's own `obj/` models in the field, read their bounds; make and draw meshes of the mod's own (1.2) |
| `settings` | read the values of its own settings pages (`mod.json` `"settings"`), which the player changes in the camp menu's Abilities screen (1.1) |
| `party` | read the party beside Sora and decide who stands in the field (1.4) |
| `net` | UDP packets to and from games on the player's own network only; never the internet (1.6) |
| `session` | start from the title, travel where another player went, lock the debug menu (1.6) |
| `players` | show other players' Soras in the room and their Gummi ships on the world map (1.7) |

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
| Log lines | 200 per second, 1000 characters each | — |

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
3. **`kh2_tick`.** Once per field tick (60 a second) while the field runs, on the
   game's thread, with the `tick_ms` limit. The mod reads the tick's snapshot and
   events and says what it wants changed.
4. **`kh2_stop`.** When the game closes normally, with a 100 ms limit. Not called after
   a trap or overrun.

A mod's state lives for the whole session, across area changes; ticks pause while the
field does not run (title, world map, movies, loading).

## The tick

Each tick, after the pad is read and before Sora moves:

1. The game makes a **snapshot**: input, Sora, camera, area, enemies, events since the
   last tick.
2. Each code mod's `kh2_tick` runs, in the Mods screen's order. Host functions read the
   snapshot and record **requests**.
3. Requests are applied: control lock and blocked buttons go into this tick's input;
   position and facing are set after Sora's move (a mod has the last word); the pose,
   camera and HUD are applied to every frame until the mod changes them.

Requests that hold until changed: control lock, blocked buttons, hidden HUD, camera
override, bone pose. Requests that apply once: position, facing, HP, MP, damage, sounds.
The HUD draw list is replaced by each tick's list.

With several code mods: locks, blocks and hiding add up; a camera, a pose or a position
from a later mod in the list wins.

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

- Blending a shown game model's motions or posing its bones one by one (`model_play`
  plays one of its motions), shadows under a mod's meshes, playing the game's effects on
  demand.
- Sound formats other than .wav and .ogg (`sound_load`): a mod decodes those itself
  and hands over samples.
- Running other programs: a mod cannot start a tool (a converter, a decoder) on the
  player's PC.
- Party members' actions and AI (the `party` group, 1.4, reads them and decides who
  stands in the field); Drive forms, magic and
  commands by id.
- Menus and the camp; save files themselves (the progress in them is the `save` group,
  1.3).
- Rebinding a mod's keys from a screen (bindings are fixed by the mod).
- Models, meshes and control off the field, and drawing or sound in cutscenes, the
  ending and the Gummi Ship: mods are ticked there (1.3, `screen`); the title and the
  world map draw their HUD and play their sound.
- Networking of any kind, and talking between mods: by design (burba, 2026-11-29),
  not a gap.
- A file picker on Linux and Android: there the `needs` path is written into
  `mods.json` by hand (the docs say how).

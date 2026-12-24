# T725 — The preloader during play: rooms next door, sounds, summons; a Skate 3 step in the quick start

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-15, burba (through the project coordinator): "the preloader should be preloading load
times and rooms and models and worlds and sounds music all that stuff so that theres no lag", then "also make
another option after asking if you want to preload, make it ask if you wanna locate your skate 3 for skate 3
physics or you can skip it". Gate: none advanced (load-time work, no game rule changed). Prerequisites: the
launcher's preload setting (T435), the threaded area load (T237/T433), the enemy read-ahead (T432), the Drive
kits built ahead (T720), the cleanup pass (T717). Build identity: local `main` after `ba315345`. Source: the
selected Steam KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: room soaks in `%USERPROFILE%\kh2-preload-out\runs\` (`off1`-`off6`,
`on1`-`on9`, `ra1`, `warm1`, `gate-off`; each `run.jsonl`, `stderr.txt` and `summary.txt` with the peak commit),
the scripts `run.ps1` and `summ.py` beside them, and summon tours `%USERPROFILE%\kh2-summon-out\base-summon*` (the
T723 build) and `preload-summon2*` (this build).

## What was preloaded before

- The launcher's Preload setting (`preload.rs`) reads the six packages once into the system file cache; nothing
  decoded is kept.
- An area is decoded on a worker while the door's iris closes (`room_area::start_area_job_with`); its enemies are
  read with it (`enemy_prepare`). The title reads the world map ahead (`host.rs`); a save point's World Map row too.
- Drive form kits are built in the background in every room (T720); spells, limits, reaction commands and the
  room's effect sources are read at the room load; music decodes on its own thread at an area change.
- No sound file is read during play, but every sound effect, voice line, ambient bed and spot sound was decoded
  to PCM on the game's thread the first time it played (`Banks::request`).
- A summon's call read and decoded its model, textures, motions, script and tables on the game's thread every
  time it appeared (`summon::spawn`), with no cache.

## Change

- `area/read_ahead.rs`: with the Preload setting, the maps the current area's exits lead to (map, remaster
  images, room models and textures, map objects, map effects, occluders) are decoded on a background thread 2.5 s
  after an area loads, one at a time with a rest between, at the lowest thread priority (`audio::memory::
  lower_this_thread`; `visual::par` workers it starts lower themselves too). What is kept depends on the map name
  and the source only; the story state, entrance and programs are still run at the door. An entry is handed over
  (moved, not copied) when its area loads; a map no longer next door is dropped. Bounds: 6 entries, an eighth of
  the PC's memory up to 512 MiB (estimated bytes), off on Android and under 8 GiB. The census shows
  `read_ahead` (bytes, entries). `KH2RW_NO_READ_AHEAD=1` and `KH2RW_READ_AHEAD_LOG=1`.
- `Banks::warm_fresh`: with the Preload setting, the short streams (1 MiB or less encoded) of every bank
  registered since the last tick, and the ambient beds of the current and next areas, decode on a low-priority
  thread after 2.5 s (64 MiB a pass); `request` takes them in. The clip trim of T717 still bounds the total
  (warmed clips are stamped as just used, so they go after older ones). The census shows `main_decodes`
  (decodes left on the game's thread and their ms). `KH2RW_NO_SOUND_WARM=1`.
- `summon.rs`: a summon's object-only parts (objentry, model kind, attack shapes, clips, PRTY speeds, capture
  holds, flight record) decode on a worker from the moment it is called (during the call's wait) and are kept for
  the session (one slot per summon object). Event `summon_parts` (decode and wait ms).
- `room_music.rs`: a battle switch while the battle track is still decoding waits for it instead of taking the
  battle state without its music (that encounter had no battle music).
- The Drive kits (T720) and the cleanup pass (T717) are unchanged: the read-ahead cache lives outside the game's
  objects and is never swept; the sound clips stay under the existing trim.
- Launcher (`launcher.rs`, `menu_screens.rs`, `folder_dialog.rs`): the quick start has a third step, "Locate Skate 3
  for Skate 3 physics?", with "Locate Skate 3" (File Explorer's file picker for an `.iso` or `default.xex`, the
  in-window browser elsewhere; the disc is checked by `skate_source::admit` as before) and "Skip". Settings has a
  "Skate 3 physics" row (ON/OFF, opens the same picker) and "Stop using Skate 3" when one is set. Back from the
  step returns to the preload question. `QUICK_START` is 2, so a finished older quick start is asked once again.
  The Preload texts say what the setting now also does.

## Checks

| Check | Result |
| --- | --- |
| Door into a read-ahead neighbour (tt05 → tt06, tt07, tt03, tt00; soak warps, release) | worker 293-572 ms → 31-95 ms, maps handed over with 0 ms wait (`on1`-`on9` vs `off1`-`off6`) |
| Door into an area that was not next door (warps back to tt05) | 323-481 ms off, 337-650 ms on (no hit; the background work competes) |
| Frames over 50 ms during play (not in a transition, after the start), 90 s soak | off 2-6 (4 runs); on, last build 4-9 (2 runs); an earlier build had a 355 ms frame from the census waiting on the cache lock, fixed |
| Sound decodes left on the game's thread, same soak | 61 decodes, 120-149 ms total → 42-52, 74-126 ms |
| Summon appearance frame, `--summon-tour` in hb04, release | 194 / 464 / 248 / 385 ms (T723 build) → 60 / 87 / 109 / 232 ms; parts decoded in 133-395 ms off the game's thread, spawn waited 0.0-0.05 ms |
| Peak commit, soak | 1,477-1,505 MiB off → 1,808-1,899 MiB on (about +380 MiB: maps next door, warmed clips) |
| Preload setting off (`gate-off`) | no read-ahead lines, `read_ahead` [0, 0] |
| `cargo fmt --all --check`, `cargo clippy -p main -p visual -p data -p audio --all-targets --locked -- -D warnings`, `cargo test -p main --lib read_ahead` (1 test), release build with `skate3` | PASS |
| Skate 3 step by hand (picker, skip, settings rows), real door play with the iris, installed-game comparison | NOT RUN |

Uncertainty: in real door play the area decode already ran under the 71-frame iris close (about 1.2 s), so on this PC the doors did not hold black for long before; the read-ahead pays off where a decode outlasts the iris (slower disks or CPUs, a busy PC) and in warps. The first summon of a session still builds its meshes and textures on the game's thread (the 60-232 ms left).

The iris-opening frames after a door (GPU uploads of the new area, 50-150 ms) are unchanged, as is the capture-kit rebuild an area with new captors starts (`boss::area_captures` → `base_kit_changed`). World entry (another world, the world map) still decodes at its loading screen; there is no prefetch from the world map into a world.

Verdict: PASS for the measured load and summon timings; PARTIAL for "no lag" as a whole. Next: GPU upload of an area while the iris opens, the first summon's meshes, world-map → world prefetch.

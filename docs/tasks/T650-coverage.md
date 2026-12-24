# T650 — Coverage: every source file reviewed for speed and readability

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Part of [T650](T650-readability-refactor.md). Four read-only reviews (2026-11-12) covered every `.rs` file of the
default build: `source/game` + `source/data`, `source/visual` (with `effect`) + `source/audio` + `source/movie`,
`source/main/src/test_room*`, and the rest of `source/main` + `validation` + the Cargo files. The Skate 3 extras
(`source/extras`) were left out (optional build). A finding was acted on only when a measurement (the allocation
and CPU profiles of the test room, Twilight Town and the world map) showed it costs something, or when it was free
and exactly equivalent. "Done" names the commit's subject; "Left" says why.

## What the reviews found, by crate, and what was done

| Crate / folder | Files | Hot-path findings | Done | Left |
|---|---|---|---|---|
| `game/enemy` | 71 | script thread name copy per run; placeholder thread per child per tick; side-thread lists; trap lookups (22 chained matches); `can_decide_command` clones two objects | name on the stack, children run in place (collision/enemy commit) | trap lookup table, side-thread list reuse, `can_decide_command` clones: script-path changes not shown by the profiles |
| `game/collision` | 2 | a `Vec` per polygon tested (`corners`), found/edge lists, gather lists per query | corners and found lists on the stack, gather lists pooled | `push_walls` heights (small) |
| `game/player` | 59 | small candidate lists per AI decision, `swept` volume Vecs, targeting shapes; 2,876-line `impl Player` | `impl Player` split into `controller/` | the small lists (low cost in the profiles) |
| `game/area`, `event`, `save`, `gummi`, `minigame`, `world_map` | 67 | rumble motor clone, subtitle/window Vecs per frame (events), Balloon Bounce trampoline Vec ×20 per tick (minigame only) | — | each is per-scene and small; not measured in the modes run |
| `data` | 114 | motion evaluation re-decodes ~20 tables per call; OMD/shape records Vecs per frame; library lookups scan all six indexes; model bytes parsed 4–6 times per model at load; three MD5 copies, ~20 byte readers | evaluation plan per motion; OMD/shape records on the stack / reused; hashed lookups in the shared index records | model re-parsing at load (4–6×) and the duplicated helpers: larger API changes, load-only |
| `visual/effect` | 20 | program/part list copies per instance per tick; frame lists dropped and rebuilt; ribbon/thunder/refraction Vecs | VM list reuse; frame lists keep capacity; sprite list reuse | ribbon (~15 Vecs per part per tick), thunder heads, refraction triangles: rarer effects |
| `visual` | 90 | HUD canvas buffers and frame lists per frame; glow bind groups per frame; mesh upload Vec per mesh, set/map per frame; `set_positions` walks positions twice; PBR prepass options | HUD buffers kept and lists pre-sized; glow groups cached; upload list per frame; exact length | PBR prepass/deferred plugin options, overlay quad lists, sprite_player sort per frame, input family string: small; overlay/PBR need pixel checks |
| `audio`, `movie` | 8 | reverb `%` per sample; movie frame copied twice | reverb wrap | movie copy (decoder thread, movies only) |
| `main/src/test_room*` | 121 | camp panels built every tick; ~20 env reads per tick/frame; JSON log records built without a log; Sora's bones/joints/chains cloned per frame; spell pose snapshot per tick; deck labels and second deck Vecs per tick; Keyblade evaluated twice per tick; giant functions | camp inputs deferred; env read once; logging gated; present buffers reused; spell snapshot gated; options parser and camera step split out; `test_room.rs` and `party_room.rs` split | deck labels, Keyblade memo, enemy gallery linear finds, outfit strings, the other giant functions (simulate's deck section, `load`, the party tick, `combat_tick`, `drive_fx::tick`, ...) |
| `main` (other) | 75 | 03system.bin read 4× per area open; font archives read 2–3×; message archives re-read; voices decoded serially; world map present Vecs per part per tick; env reads | 03system once; fonts once; world map present; env | message archive re-reads, parallel voice decode, launcher boot scan, world map menu items per tick |
| `validation`, Cargo | 3 (+ Cargo files) | `glam` unused in `main`; the `debug` Bevy feature is load-bearing (host part swap names resources) | — | `glam` removal (no effect on the build's speed) |

## GPU skinning

The Keyblades, Donald's and Goofy's weapons, the world map's actors, summons, the camp menu models (and the
game-over Sora) and the townspeople are skinned on the GPU, each in its own commit (see the task record). The first
revert was for black captures that turned out to be a minimized window.

## Hand splits

`simulate` (`command_menu`), `prepare_with` (`ScheduledTour`) and `load` (`load_hud`, `menu_forms`,
`start_party_load`, `finish_party_load`). The loops of `party_room::tick`, `enemy_battle_hits::tick`,
`combat_tick` and `drive_fx::tick` are left whole (their steps share 14 to 20 borrows; see the task record).

## Not changed on purpose

- **Behaviour finding, not speed:** `main/src/cutscene/fx.rs` keeps running effects in a `HashMap` and steps them in
  its iteration order with one shared RNG, so which effect gets which random numbers changes from run to run when two
  run at once. Fixing it needs the executable's order (not traced); left as it is and reported.
- The validation re-hash of the exe for movies and the loading heart's session check: AGENTS.md's source policy.
- Printed JSON summaries at load: tours read them.
- Bevy's own per-frame costs (winit runner system states, wgpu label strings in `encode_render_pass`, the render
  graph): outside this code base.

## Files

Every file under `source/game`, `source/data`, `source/visual`, `source/audio`, `source/movie`, `source/main` and
`validation` was read or scanned by one of the four reviews; tests and probe/example binaries were checked only for
dead code: 630 `.rs` files (the Skate 3 extras and the Android test app excluded). The reviews' per-file notes
(one line each) are kept with the private evidence (`%USERPROFILE%\kh2-refactor-out\review\coverage-*.md`); this
page keeps the outcome by crate.

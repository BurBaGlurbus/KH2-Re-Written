# T717 — The cleanup pass ends spell loops, stopped battle-paused music, and sweeps rooms with no door

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba: "make a advanced garbage collection system for this engine that gets rid of stacking
effects, unused things in the background, looping sounds, music". Goal: find what still piles up past T298's central
cleanup (`test_room/cleanup.rs`) and remove it without changing what normal play shows or plays, and without removing
anything still in use. Gate: session hygiene (no gameplay rule changes). Prerequisites: T298's cleanup and census.
Build identity: local `main` at `d2b159f9` for the before build; the after build adds only this change (another
thread's uncommitted timing prints in `character_kit.rs` and `drive_room.rs` were in the working tree and are not part
of this task). Source: the selected Steam KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: four five-minute `--soak` runs of a `perf-diag` build (two before, two
after), their logs and per-frame records, in a private run folder; the private build folder was removed after review.

## What piled up

Measured with the census line, which now also counts the mixer's looping, paused, muted and silent voices (with the
looping keys), the placed and owned sound maps, and the per-object sound maps (`motion_sounds`, `actor_held`,
`actor_centres`, `actor_stopped`, `party_voices`, `mission_damage_seen`, `enemy_voice_banks`).

- **Spell loops never stopped.** A spell element's own sound plays placed and follows the element; when the element
  finished, nothing stopped it. Magnet's field (magic 4, effect 3) starts looped sound 169: in the one-room arena soak
  it started at tick 789 and was still looping at tick 17944, and every later cast added another voice (looping voices
  3 to 6 with the same three keys). Drive elements other than the map's and the save point's had the same gap. Only a
  door's or a round's cleanup faded them, so a room never left kept them for good.
- **A stopped field track could come back.** Under battle music the field track is paused by a fade (`FadeEnd::Pause`).
  A paused voice does not advance, so the room change's fade-to-stop never finished; the new room's track started under
  the same key, and the next battle's end (`resume` of that key) brought the old track back over it. Found in the code;
  the soaks did not change room during battle music (paused voices peak 0 in the room soak), so it is shown by the unit
  test only. `stop_loops` had the same blind spot for paused loops.
- **Nothing cleans a room that is never left.** Every cleanup scope is a door or a duel round, so a long stay ran none.
- **Did not grow** (both runs): effect elements, meshes, materials and entities return to their level after each door;
  sound banks stay at 13 or 14 (91 MiB) and decoded clips at 14 to 21 MiB (budget 256 MiB); the per-object maps peak at
  7 entries. Heap climbs about 90 MiB over the first lap of ten worlds and holds on the second lap; it is the same in
  both builds and its owner was not found.

## Change

- `audio::Mixer`: a voice paused by a fade is marked `parked`; a later stop fade (`fade(.., Stop)`) or `stop_loops`
  removes it at once (it is silent already). `hold` (the cutscene pause) is unchanged. `end_loops(key, s)` fades only
  the looping voices of a key, so a one-shot under the same key plays to its end. `census()` reports the voices by state.
- Spell and Drive presenters: an element that finishes puts its followed sound on `Game::loop_stops` unless another
  running element still follows it (`cleanup::end_element_loops`). `room_sound::play_sounds` fades those loops over half
  a second, the fade a map effect's end uses (FUN_1401de500, 0x78 units); an `element_loop_end` log record names them.
  [Inferred: that an element's end ends its own loop the way a map element's does; the spell path's own stop was not
  traced.]
- `cleanup::Scope::Sweep` every 3600 field ticks without a door: caches let go of containers nothing holds and the clip
  budget applies; nothing running is ended (`Policy::ends` false). A door restarts its clock.
- The queue ceilings and census include `loop_stops`.

## Measured

Same PC, other threads' compilers running, so frame times are left out; counts do not depend on them. Each run is one
`--soak` of 18,000 ticks (five minutes of field time). Arena: `test-room-arena-07.json`, no doors. Room run:
`area-tt05-01.json` with `--soak-rooms 2:4,4:9,5:2,6:9,7:5,8:2,10:4,14:0,16:1,18:10 --soak-rooms-every 1200`
(14 room changes over ten worlds).

| One room, five minutes | Before | After |
| --- | --- | --- |
| Looping voices, peak / at the end | 6 / 6 | 3 / 2 |
| Looping keys at the end | 169 (Magnet), field and battle music | field and battle music |
| Voices at the end | 11 | 6 |
| Magnet loops ended with their element | 0 | 4 of 4 casts (about 213 ticks after each start) |
| Sweeps / what they released | none | 5 / nothing (no container was unheld), under 0.01 ms each |
| Effect elements peak (Drive / spell), entities at the end | 29 / 13, 1,578 | 29 / 12, 1,578 |

| Ten worlds, 14 doors | Before | After |
| --- | --- | --- |
| Voices peak / at the end | 21 / 8 | 13 / 2 |
| Loops left for the doors' cleanups to fade | 5 | 2 |
| Effects the doors' cleanups ended | 36 | 36 |
| Heap, highest in each sixth of the run (MiB) | 570, 770, 1,199, 793, 999, 843 | 570, 767, 1,196, 793, 996, 843 |
| Sound banks / decoded clips at the end | 14 / 20 MiB | 14 / 20 MiB |

Autoplay diverges between runs (casts and hits land differently), so single counts other than the loops are not a
change of this task. Memory did not change: the pile-ups found were voices, not bytes.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p audio --locked stopped_pauses`: a battle-paused track stopped by a room change does not return over the next one; an element's loop ends while a one-shot under its key plays on | PASS |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p audio -p main --all-targets --locked -D warnings` | One error, `too_many_arguments` on `drive_room::present`, from another thread's uncommitted edit in that file; none in this task's files |
| Release `perf-diag` build, four soaks, no panic, all rooms loaded | PASS |
| A room change during battle music in the game itself | NOT RUN (unit test only) |
| Side by side with the installed game (Magnet's hum ending) | NOT RUN |
| Full test suite | NOT RUN by the project's rule (one or two covering tests) |

Verdict: PASS for the two sound pile-ups and the sweep's safety (it ends nothing). Uncertainty: the half-second fade
for a spell element's loop is the map element's, not traced for spells; the sweep found nothing to free in these runs.
Next: find the owner of the heap's first-lap climb (about 90 MiB), and the world map's own effect presenter, which this
pass does not cover.

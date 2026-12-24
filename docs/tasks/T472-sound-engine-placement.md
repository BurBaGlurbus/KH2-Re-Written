# T472 — Sound engine: sound kinds, the curve, positional sound

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba in the project thread (GitHub issue #182). Gate: sound; no final gate is inferred.
Prerequisites: sound-01 (banks and requests), T117 (room ambience). Build identity: local `main` from `5165968` plus this change, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\sound-engine-20261107\sound-engine-spec.md` (headless Ghidra 12.1.4 on a read-only project copy; a survey of all 431 `se` banks in `data\survey.txt`; callers of the request routines in `out\refs182.txt`).

## What the executable does

- A sound's header (`SoundBasicDesc`) has its bus (+1), priority (+2), type (+3) and attribute bits (+4). Types 12 and 13 (13 sounds in the shipped banks) are random and order sounds with 8-byte items {track, audio, weight, group}. A random sound takes the first group whose cumulative weight reaches a 0..99 roll, avoiding the last pick (`FUN_1400c2910`); an order sound steps to the next group and always adds its weighted layers (`FUN_1400c3c40`).
- Every non-music track's volume v plays at 2v − v² (curve type 6).
- Buses 2, 3, 7 and 8 are 3D: their sounds are point sounds heard from the camera. Full volume to 560 units, then linear to silence at √(3D rate) × 355 (12soundinfo +0x02 per room), up to 18 % less behind the camera, constant-power stereo pan. A request without a place sits at the camera: full volume, centred (0.707 a side).
- The rooms have no Sd layout pages; their area sound is the 12soundinfo row (ambient bed, reverb level, 3D rate) and spot sounds on map collision polygons.

## What was built

- `data::scd`: the header fields, the random and order items and the two picks.
- `visual::sound`: the picks with the bank's last-pick memory; a request's gain without a place (the curve, and the centre on 3D buses) and with one.
- `audio::spatial`: the camera listener, distance, rear cut and pan; `Mixer::play_panned`.
- The room's 3D rate sets how far sounds carry; the prize and item-box bounces, flights and pickups play at their place (`FUN_1404132d0`, `FUN_140413650`, `FUN_1403f88c0`, `FUN_1403f8a10` → `FUN_1401de150`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (clean export of `HEAD` plus this change) | PASS |
| `cargo test --locked -p audio -p data -p visual -p main` (new: picks, header, curve, stereo law, distance and rear) | PASS |
| By ear against the installed game in Twilight Town and a battle | NOT RUN |

## Uncertainty and what is not built

- Reverb: the per-room level (12soundinfo +0x00) is traced, but which buses send to it and at what level is not (the engine config's ROUT/ATTR chunks are undecoded). No reverb is built.
- Spot sounds on collision polygons (5 rows of 12soundinfo use them) are not built.
- Only the prize and item-box sounds are placed. Most other effect sounds go through routines that were not traced to a place; they play centred, as an unplaced request does.
- The listener's handedness was not checked in game (left/right could be swapped).
- Stereo clips are not panned [I].
- Levels change: 3D-bus sounds without a place now play at 0.707 and every effect takes the curve. This follows the trace and needs an ear check against the game.

## Verdict

PARTIAL: sound kinds, the curve and placement follow the executable for the sounds wired; reverb, spot sounds and most placed sound sources remain.

## Next

Trace which object, motion and hit sounds go through `FUN_1401de150` and place them; decode the config's routing for the reverb; build the spot sounds.

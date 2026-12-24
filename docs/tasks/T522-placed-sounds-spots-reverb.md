# T522 — Sound: placed field sounds, spot sounds, room reverb

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-09, requested by burba in the project thread (GitHub issue #182). Gate: sound; no final gate is inferred.
Prerequisites: T472 (sound kinds, the curve, the camera listener). Build identity: local `main` from `1b0a5ffc` plus this change, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255); the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\menus-sound-20261108\sound-placement-spec.md` and its `sound\` folder (headless Ghidra 12.1.4, read-only project copies; data scans of every map and se bank). Run outputs: `%USERPROFILE%\kh2-menus-sound-out\hb23`, `hb23.jsonl`.

## What the executable does

- Sounds "at an object" pass the object's origin (`FUN_1403b5b40`: obj+0x670) to `FUN_1401de150`: motion triggers, weapon swings, voices and footsteps at the actor; a hit's sound at the struck object (`FUN_1403d12c0`).
- Spot sounds: at collision load every polygon with `(attr >> 17) & 3` set gets one looped request of the room's 12soundinfo +0x0A sound from its ambient bank (`FUN_140172a30`, `FUN_140189b60`, `FUN_1401de010`). Its place is fixed when it starts: the camera eye's projection when it lies over the polygon, else the nearest edge point, within 5000 (`FUN_140189990`); out of reach later, it is silenced for the room. Only hb23 (6 polygons, se005 #25) and hb25 (4 polygons, se019 #26) have them.
- Reverb: the engine config's ROUT and EFCT chunks are empty; the code builds one XAudio2 reverb. Sending voices reach the master dry at presetDry and, summed to mono, through the reverb at presetWet × level (`FUN_1400aa320`). Sound init picks preset 4 (wet 0.3, decay 2.2 s); the room's level is 12soundinfo +0x00 × 0.01, −1 → 0.2 (`FUN_140137c00`).

## What was built

- Sora's swings, voices, cloth sounds and footsteps, the hit sounds of Sora's blows and of blows on Sora, and the battle enemy's motion sounds go through the placed queue at their object's origin.
- `test_room::spot_sounds`: the flagged polygons, the nearest point, start, fixed place, silencing; their gain and pan follow the camera each frame.
- `audio::reverb` and `Mixer::play_reverberant` / `set_reverb`: one mono-send reverb (a Schroeder reverb tuned to preset 4's decay and HF damping), wet 0.3 × the room's level; 3D-bus placed sounds and spot sounds send.
- The first room now takes its row's 3D rate, reverb and spot sounds (before, only room changes did).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| Unit tests (new: reverb level and decay, nearest point, spot silencing) | PASS |
| 240-tick `--autoplay` in hb23 (`hb23`) | PASS: six spot sounds start at tick 1, se005 #25 on polygons 10, 13, 16, 28, 36, 47 with their own gain and pan; footsteps log a placed gain and pan. |
| By ear against the installed game | NOT RUN |

## Uncertainty and what is not built

- XAudio2's reverb is not reproduced; which voices send to it is untraced (3D-bus sounds here [I]).
- Party members' sounds, the enemy roster's script sounds, victim sounds and the other `sound_queue` sources still play unplaced; effect sounds were placed by T510 on main.
- Sounds started at a place keep it (except spot sounds); following a moving owner each frame is only done for effect sounds (T510).
- Trigger 8's "same id still playing is not restarted" rule is not built.

## Verdict

PARTIAL: Sora's and the battle enemy's sounds, spot sounds and the room reverb follow the trace; the remaining sources, the exact reverb and the listening check remain.

## Next

Place the party's and the roster enemies' sounds; the trigger-8 guard; an ear check in Twilight Town and hb23.

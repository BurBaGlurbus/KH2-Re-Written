# T462 — Atlantica: merman Sora swims; the musicals' rules

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project thread (GitHub issue #166, its first half). Gate: merman movement; no final gate is inferred.
Prerequisites: T460 (player classes), T330/T332 (world bodies). Build identity: local `main` at `6d3175e` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\world-players-20261107\merman\merman-spec.md` with its decompiles (`g1..g15`); run output under `%USERPROFILE%\kh2-wp-out\`.

## What the executable does

- Object 0x3be (P_LM100, PRTY record 8) is `YS::LMPLAYER` (FUN_140405fa0), kind 8; its init starts `ACTION_LM` (0x1d, flags 0x18a). Its other slots are plain `YS::PLAYER`'s: no Drive or form rules.
- Flag 0x8 makes the shared move request (FUN_1403a8fa0) three-dimensional: the camera-relative stick, flat, at walk (obj+0x128) or run (obj+0x12c) speed by the 0.8 threshold, plus a vertical part of obj+0x13c (PRTY word 8 = 8) from the logical pad bits 29 (down) and 30 (up), which bit 32 cancels. With the default stick role those come from the right stick up, the right stick down and R2 [I: read from the pad table, not checked in game]. The keyboard-and-mouse flag doubles the vertical speed (not built).
- `ACTION_LM`'s velocity (FUN_140424530 → FUN_1403b7ad0) eases toward the request keeping PRTY +0x28 (0.85), or decays by PRTY +0x2c (0.92); no gravity, no buoyancy, no depth limit in the code. The facing turns toward the request at obj+0x134 (PRTY turn, 6° a tick).
- Motions (FUN_140424570, blend 20, while range 0 holds): float 0, swim 1, fast swim 2 from (walk + run) / 2, straight down 0x9a, straight up 0x9b.
- Flag 0x2 blocks the jump-button abilities; PTYA set 8 is the empty placeholder, so the merman has no attacks.
- `ACTION_LM_SWIM` (0x27, message 0x1a6): a dash of SSTM +0xe0 (18) held at +0xe4 (6) with +0xe8 (0.96) while motion 0x97 plays. `ACTION_LM_DOLPHIN` (0x28, message 0x1a5): a ride toward a target object, 20 far / 8 near, with no steering, ending at 4 toward it with motion 0x99. Both are started by messages that no code sends with an immediate: the senders are in Atlantica's scripts and are not found.

### The musicals (private `musical\musical-spec.md`)

- A musical is an event script (901 in lm04, 902 lm01, 903 lm03, 904 lm09, 905 lm04, and 900 in lm02); the song's number is its mode (FUN_1402d9ae0). Head op 0x32 (FUN_1402d9e50) sets the beat P (18, 26, 18, 12, 13) and resets the score; op 0x33 (FUN_1402da0b0) makes a note: spawn frame F, kind, beats N, lead A, half window W, value V, jump frame J, actor and bone. The target is `N × P + A` after F.
- Kinds 0, 1, 3 want Square, 2 the decide button, 5 Triangle, 6 a mash of decide. A press from `T − P` is Bad, from `T − W − 1` Good, `T − 2..=T` Perfect, then Bad until the note expires at `T + W` (a Miss if never pressed) (FUN_1402deb20). Perfect: combo + 1, score + 1.5 V. Good: score + V, combo reset. Bad/Miss: combo reset; only song 3 subtracts V, and kind 1 (V negated) pays when left alone in songs 3 and 5. The mash (FUN_1402dfa80) scores each press from A to T, Good for the first 3 (5 when N > 3), Perfect after, without touching the combo.
- Op 0x34 jumps to the last hit note's J; op 0x51 signal 100 judges (FUN_1402d9ee0): song 1 its counter moved off 5, song 2 a combo of 5, songs 3/4/5 a score of 6000/8000/30000 (song 3's score is held within ±10000), 900 any score. The result is group 0x8f with sound 12020 or 0x90 with 12021; the event's end raises field signal 0x12 (cleared) or 99. Nothing writes the save.

## Changes

- `player::merman`: the request, the motion choice, the 3D velocity step, the vertical bits, the tuning (PRTY word 8 and the swim dash's SSTM fields), the swim dash's start, with tests.
- `player::Player`: `merman_tuning` and `swim`; with the merman's tuning set, `tick` swims instead of walking (no gravity, no jump, no attacks), on the two-frame step, colliding with the map.
- `drive_room`: while the body on screen is `YS::LMPLAYER` the swim is on; the vertical part is the room's logical pad bits; the merman's kit loads motions 0x97..0x9b.
- `world_player_tour` [Test]: `KH2RW_WORLD_PLAYER_TOUR=11,<area>` swims forward, forward and up, then straight down.
- `event::musical`: the note record, the zones, the judgements' score/combo/counter, the mash, op 0x34's seek, song 3's clamp and each song's clear rule, with tests from 902's first note.
- `cutscene::musical`: `kh2fm event --event lm:<area>:90x` plays the song: ops 0x32/0x33/0x34/0x51 from the script, the notes on the event's frames with the pad's Square / Triangle / decide (keyboard, mouse or gamepad as the room reads them), op 0x34's jump on a hit (the skipped stretch's notes dropped), the judgement sounds (12101..12103) and the result (12020 / 12021), and `file/us/mg_lm_mu.2ld`'s prompt base groups (0x67..0x6f), popups (0x8c..0x8e) and result (0x8f / 0x90). An unattended run presses each note on its Perfect frame.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` on the changed files; clippy in a private copy of `main` with only this work | PASS |
| `cargo test -p player --locked --lib` (request, motions, velocity, tuning, a swim in three dimensions) | PASS |
| `cargo test -p event --locked --lib musical`; clippy of `event` | PASS (5 tests) |
| Unattended Atlantica run (lm01, warped from lk05; `kh2-wp-out\lm1`) | PASS: kind 8, class `Merman`; forward at 7 (fast swim, motion 2), forward and up (vertical 8), straight down with motion 0x9a; the Drive row greyed |
| Event 902 (lm01) played unattended (`kh2-wp-out\mu902`) | PASS: notes spawn on their frames and are judged Perfect (150 for V 100), the combo builds to 10, op 0x34 jumps on hits (331 → 526, …), signal 100 clears song 2 (max combo ≥ 5) and the CLEAR art shows; the ring prompt draws under the sung subtitles |
| Played by hand with a pad | NOT RUN |
| Against the installed game | NOT RUN |

## Uncertainty

- Which writer fills obj+0x128/+0x12c/+0x134/+0x13c was not found; the PRTY row's words are taken (FUN_14040a480 copies words 0–3 and 8 there for every object).
- The pad bits' button names are read from the table, not seen in game.
- A floor under a sinking merman stops him; the original's map response is the shared collision's [I].
- The swim dash and the dolphin are built only as far as the dash's start (no script sends their messages yet).

## Verdict

PARTIAL: free swimming and the musicals follow the executable and a song plays from start to its clear screen; the swim dash and dolphin triggers, the prompts' follow of the actor bone, the button glyph, the rings' countdown, the gauges, the field signals 0x12/99 and the song select (`lm_al.2ld`) are not built.

## Next

Place the prompts at the note's actor bone (FUN_14016b320), draw the glyph and GAUGE3/GAUGE4, raise 0x12/99 to the area, and find the Atlantica scripts that send 0x1a5/0x1a6.

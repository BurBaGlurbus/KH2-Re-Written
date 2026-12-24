# T874 — The engine's own control-off setters; Sora's +0x124 bit 21; the Scan gauge on a secondary HP pool in a run (#53)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T874 |
| **Gate** | G-LOCKON, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 35) |
| **Prerequisites** | T819, T428, T638 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126e` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r35a` (FUN_1403ad2d0 / FUN_1403acde0 / FUN_140401410 / FUN_140400da0 / FUN_140395650 / FUN_140395660);
- `r35b` (FUN_1403d6560, FUN_1403bfa40);
- `r35c`–`r35f` (the writers of Sora's +0x124 bit 21: FUN_1404150e0, FUN_140415500, FUN_140415b40, FUN_140415c20, FUN_140415ff0).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\scan-a.*`, `scan-b.*` (al05 program 62, B_AL020; `--boss-fight --autoplay`, `KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1 KH2RW_TOUR_SCAN=<tick>`). Room file `.local/test-room/r35-al05.json`.

## What the original does

- **The control-off array** (DAT_142a171e8) is set and cleared by the engine itself:
  - an event's start (FUN_1403ad2d0) turns bits 0 and 1 off, unless the event record's +2 bit 3 is set; its end (FUN_1403acde0) turns both back on, unless the end's flag bit 5 is set;
  - a talk's start (FUN_140401410) turns bit 0 off; its end (FUN_140400da0) turns it back on, unless an event is current (FUN_1403ac220);
  - FUN_140395650 / FUN_140395660 are plain wrappers for bit 0.
- **FUN_1403bfa40** (the follow gate's term) also shuts while Sora's +0x124 bit 21 is set. Sora's special-motion routines (0x1404150e0..0x140416000) set it. A script reaches it with `obj_set_flag` 53: FUN_14042f350 sets bit `n` of the words from +0x120.
- **ENMP rows 25, 114, 138, 172, 200 and 244 have secondary HP pools.** The scripts that bind them are B_AL020 (al05, program 62), B_MU120 (mu08, 79), B_EX330 (eh22, 72 / 90) and N_TR010_BTL_L.

## Changes

- `enemy::world`:
  - `set_control_off` (the engine's setter);
  - `set_player_state_word` / `player_state_bit` (Sora's +0x124 as the scripts leave it; cleared with the control bits at an area start).
- `obj_set_flag` / `obj_reset_flag` with `n` 32..63 now write the next word (+0x124, `state_flags`) instead of nothing. On Sora they are also handed to the host.
- `current_event::tick`:
  - the current event's start and end turn bits 0 and 1 off and on;
  - a talk's start and end turn bit 0 off and on (not back on while an event is current);
  - `control_off` is logged on a talk edge.
- The follow gate also shuts on Sora's +0x124 bit 21.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| al05 program 62 with Scan at tick 31 (`scan-b`) | PASS: `scan_gauge` shows Gallery(1, 31), **pool 1**, 22 / 22. The secondary pool appears on the Scan gauge in a run |
| Same with Scan at tick 200 / 300 | PASS: shape 24, pool 0, 200 / 200 |
| The control bits at the mission's start event (tick 31) and its end (594) | NOT RUN as a gate check: the edges ran, but nothing in the run measures the gate |
| A talk shutting the gate | NOT RUN (no talk in these runs) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The event record's +2 bit 3 and the end's flag bit 5 are taken as clear.
- [U] Sora's own setters of +0x124 bit 21 (his special motions) are not modelled. Its clearers were not found by search.
- [U] Scripts' `obj_set_flag` with `n` 32..63 now changes the state bits of every object, as in the executable. No run showed a script doing so.

## Verdict

PASS for the slice. #53's remaining items are the three that no supported room exercises: dynamic camera-collision objects, the reticle's side panel, and the HUD popups stacking the gauge.

## Next

#53: burba's decision on those three.

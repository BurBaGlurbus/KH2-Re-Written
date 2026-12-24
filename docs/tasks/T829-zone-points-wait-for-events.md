# T829 — Zone points stand still while an event is current; the Light Cycle riders spawn after the start event (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T829 |
| **Gate** | G-AREA, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 13) |
| **Prerequisites** | T828, T638 (missions wait for the spawns) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125h` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- FUN_1403ff000 (`r13f`) and FUN_1403abc80 (`r13c`), with the references in `r13d.txt` and `r13e.txt`;
- the rider script's listing (session scratchpad, from `research\enemy-1to1-20261027\runs-20261030\bdx\M_EX600_LC_ATK.2.bdx`).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\tr-d`, `tr-e`, `tr-f`.

## What the original does

- **The points' update** (FUN_1403ff000). It runs the zone points other than the zone tags (type 4) only when FUN_1403abc80 answers no. FUN_1403abc80 answers yes for script status bits 8 or 1 (DAT_142a11400), a current event (FUN_1403ac220), or DAT_142a10500. So a group point spawns nothing while an event is current.
- **The mission** loads with the place (FUN_1403a3fd0), and its start event plays from there.
- **The riders' "choice" act** (M_EX600_LC_ATK, the act at the script's word 2155):
  - Each frame it reads the steering against the player (1:269, lead 100) and plays the matching lean.
  - Inside 200 units it sets a sideways move away (speed 16); beyond 300, toward (speed 6); a behind/ahead value sets speed 12.
  - It then takes the player's facing (`trap_obj_dir` of `trap_sysobj_player` -> `trap_obj_set_dir`). So the riders ride with Sora's heading and keep 200 to 300 units from him.

## What the rewrite did

`area::requests` always told the points that no event was running, and the group point near the start spawned rider 1 at tick 30. The riders started their ride during the start event, while Sora waited for it to end. They kept Sora's heading from then on, about 20,000 units to the side.

## Changes

- `area::requests` takes whether an event runs. The room passes `current_event::is_current`, or a mission not yet started that belongs to the place: here the mission waits for the spawns (T638), while the original loads it with the place.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| tr02 autoplay (`KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_TURN=left KH2RW_CYCLE_ATTACK=8`), before (`tr-d`) | Rider 1 spawned at 30, rider 2 at 344, both 15,600 to 25,200 units off. |
| After, event gate only (`tr-e`) | Rider 2 spawned at 344, 300 to 11,000 units from Sora. Rider 1 still spawned at 30, one tick before the start event was current. |
| After, with the mission gate (`tr-f`) | PASS. The mission starts first; the riders spawn at 330 and 345, beside Sora. Sora's swings struck rider 1 at 331 and 341 (`gallery_hit`, ATKP 1003, HP 10 → 7 → 4). Later the riders ride 1,300 to 10,000 units off, and the count stayed 5 (no rider destroyed) to tick 4,320. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] FUN_1403abc80's status bits and DAT_142a10500 are not read.
- [U] Why the riders drift to 10,000 units: their sideways moves are capped at 6 and 16 a tick, and the turn zones are taken differently. Not traced.
- The gate holds every zone point but the tags (types 1-3, 5-10) during events. That covers other places' events too, as the original's does.

## Verdict

PASS: the riders now come at the right time, and Sora's swings reach them. The count reaching 0 is still open.

## Next

#169: why the riders drift away after the start, the remaining rider waves, the count reaching 0, and the clear.

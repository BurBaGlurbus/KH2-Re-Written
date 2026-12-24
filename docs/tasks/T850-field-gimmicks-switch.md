# T850 — Field gimmicks: a census and a test switch that spawns them (#156)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T850 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 25) |
| **Prerequisites** | T206 (boss fights admit gimmick types 8 / 13 / 23), T700 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125u` |

Runs (outside the checkout), in `%USERPROFILE%\kh2-issues-out\pass-20261125\`: `gim-census.txt`, `gim-tt06.*`, `gim-hb08.*`, `gim-hb08b.*`, `gim-hb08c\`, `gim-he00.*`, `gim-tr02.*`, `gim-he00-140.*`, `gim-he00-35.*` (captures), `gim-tr02-61.*`. The room files `gim-*.json` are in the main checkout's ignored `.local	est-room\`.

## Background

Gimmick objects (`F_` models, object types 8, 13 and 23) join the enemy catalog only in a boss fight or under `KH2RW_ENEMY_BOSSES`. So the field rooms never spawned them, and #164's riding check (an actor standing on a moving object) had nothing to ride.

## Changes

- `data` bin `gimmick_census` (research probe; prints counts only). It reads every `ard/us/<world><area>.ard` spawn set (BAR type 12) and lists each `F_` model placed, with its object type, how many times it is placed, and the areas. Given a model, it also lists the spawn sets that place it and the area programs (type 13 `map` / `btl` / `evt`) whose commands name those sets.
- `KH2RW_FIELD_GIMMICKS=<model>[,<model>...]|all` [Test]: the gimmicks of those models join the catalog (`enemy_catalog`), and the fight check (`enemy_battle::supported`) admits them too, as a boss fight does. Off by default. While it is set, the area logs each gimmick actor's place, motion and fault every 60 frames (`field_gimmicks`).

## Findings

- The census (`gim-census.txt`). The most-placed `F_` models are F_TR100 (656, all in tr02), F_EX000 (type 8, 353 in 96 areas), F_HE030_S (type 23, 175 in he00 / he02) and F_TT060 (90). F_HB020 (type 8) is placed 15 times, in hb07, hb08, hb09, hb11, hb18 and hb19.
- F_EX000 is placed everywhere, but its archive has no object script. The catalog rejects it ("the model has no object script"; tt06 run with `KH2RW_ENEMY_BOSSES`).
- F_HB020 has an enemy-style script (appear, battle and revenge modes, `atk_magic`), HP 20 and no motion set. It is no lift.
- With the first switch build, hb08 placed F_HB020 but skipped it: only the catalog admitted it, not the fight check. With both (`gim-hb08b`), hb08 places it at its spawn point (serial 78), enables it as actor 1, and runs it for 1200 frames with no script fault. The 400-frame run (`gim-hb08c`) did not have it in view in either capture.
- F_HE030_S (type 23; its script has `move_xz` / `move_y`) is placed only by he00 btl programs 35, 137, 140, 141, 174 and he02 btl 142, 143. At the default program (`gim-he00`) and at btl 140 (`gim-he00-140`), he00 placed nothing. At btl 35 (`gim-he00-35`) it places ten. They run 900 frames with no fault, and they hover: each one's height changes from trace to trace (for example 133 → 36 → 70). One drifts about 80 units across the floor and switches motion 0 → 3 → 15. The capture shows them as the coliseum's floating pots, breakable targets, not platforms.
- F_TR100 is placed only by tr02 btl 61, 62, 63, 72, 73 and 74. tr02 at its default program and at btl 61 placed nothing (`gim-tr02`, `gim-tr02-61`); its sets were not reached.
- None of the types run is a lift or moving platform, so #164's riding check could not run.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p data --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| hb08 with `KH2RW_FIELD_GIMMICKS=F_HB020 KH2RW_AREA_ENEMIES=1`, 1200 frames (`gim-hb08b`) | PASS: placed, enabled, no fault |
| he00 btl 35 with `KH2RW_FIELD_GIMMICKS=F_HE030_S`, 900 frames (`gim-he00-35`) | PASS: ten placed, they move, no fault, seen in the capture |
| tr02 F_TR100 | NOT RUN (btl 61 placed nothing) |
| F_HB020 seen on screen | NOT RUN (not in view in the captures) |
| #164 riding on a moving gimmick | BLOCKED (no lift type found) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] What F_HB020 does in hb08: whether its script appears, casts or waits on a story flag was not traced. The run shows only that it runs without a fault.
- [U] Which `F_` types are lifts or moving platforms is not known from the names.
- [U] Whether the pots' hover heights and the drifting one match the installed game was not compared.

## Verdict

PASS for the switch and the census: F_HB020 and F_HE030_S spawn and run in field rooms. The riding check stays BLOCKED.

## Next

#156:
- reach F_TR100's sets in tr02;
- find a lift type (the census lists the rest) for #164's riding check;
- compare F_HE030_S with the installed game;
- turn the switch on by default for the types that pass.

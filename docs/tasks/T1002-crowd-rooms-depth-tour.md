# T1002 — Crowd rooms toured with the depth write (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1002 |
| **Gate** | G-EFFECT, no gate advanced |
| **Owner** | Claude (enemies thread, 2026-11-26) |
| **Prerequisites** | T1000 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at local main `fa956b79` (T1000) against the round-36 build |

## Steps

The two other crowd rooms besides Hollow Bastion, each 600 frames on the base build and on T1000's build, with `KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_CROWD_END=600`, `--crowd-tour`, captures at 150/300/450:
- `crowd-he09-charge.json` (Olympus Coliseum he09, programs [1, 193, -1]: the M_EX660 charge);
- `crowd-mu07.json` (Land of Dragons summit mu07, programs [1, 73, -1]: the M_EX760 crowd).

Recipe: `%USERPROFILE%\kh2-issues-out\enemies-1000\run2.sh`; outputs `he09-charge-{base,new}\`, `mu07-{base,new}\` and their `.jsonl` logs.

## Checks

| Check | Result |
| --- | --- |
| Both rooms run 600 frames on both builds | PASS (exit 0, a `crowd_draw` line every tick) |
| Every crowd quad writes depth | PASS: `depth_writing` equals `quads` on every line (mu07 339 of 339 at tick 600; he09 7 of 7 once the charge had fallen) |
| mu07 captures, base vs new | PASS: the near Heartless now cover the ones behind them; on the base build smaller, farther ones drew over nearer ones |
| he09 captures | PASS: nothing out of place; few members left in view by then |
| Frame cost | The crowd update and draw stay about as T620 measured (mu07 64 µs for 339 quads, hb17 112-174 µs for about 612) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- The camera in the mu07 tour sits close behind Sora, so the captures show the crowd only around him.

## Verdict

PASS for the depth write in the three crowd rooms the tests have.

## Next

#186: a frame-cost comparison with the original (needs the installed game measured the same way).

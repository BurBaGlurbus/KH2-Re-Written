# T1332: Gummi search shots lock on and curve (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1330 (gun blocks). |
| **Build/source identity** | local main after 8838d855; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- FUN_140231d10 makes every single and spread gun block (FUN_140203330) a gb::SEARCH_GUN (vtable 0x1405b60f0). Its
  fire is slot 2, FUN_140231db0.
- FUN_140231db0:
  - It places the shot (FUN_1401f1b20) and makes it (FUN_140221970, PLAYER_SHOT pools by kind 0x40..0x43).
  - It takes as the shot's target (+0xa0, FUN_1402230f0) the enemy with the smallest +0x468 below 100000
    (DAT_1405b6108). Only enemies the list DAT_140af7618 holds count, if FUN_1401e7030 lets them, and only those whose
    way from the muzzle lies within the gun's +0xa8 of the shot's direction (angle by FUN_1403b7510). +0xa8 is
    DAT_1405b5398, 5 degrees.
- FUN_140213fc0 sets an enemy's +0x468 to its distance from the ship (FUN_1401fd150).
- FUN_140201140 writes 3.0 (DAT_1405a9cb8) into every search gun's record +0x20.
- The shot's update (FUN_1402228b0, from ship-spec §5.4) first moves the shot. While the target lives, it then turns
  the shot toward the target by at most +0x20 degrees times the frame time (FUN_140217fa0, about their cross axis).
- The plain gb::GUN class (vtable 0x1405b4fc8, fire FUN_1401f1110) is what the lasers 0x1f3..0x1f5 and the guns
  0x1f9/0x1fa use. It is not built here.

## Changes [Rewrite]

- `gummi::ship::Shot` gains `target` and `homing`, and `steer` (FUN_140217fa0).
- Two new constants: `SEARCH_CONE` (5 degrees) and `SEARCH_TURN_DEGREES` (3).
- In `main::gummi_flight`, each block's shot takes the target as above, at the moment it is fired. Each tick the shot
  moves, then steers toward its target while the target is neither destroyed nor gone. A lost target is dropped.

## Runs

Private run folder `kh2-issues-out/pass-20261215/runs`. Command:
`EXTRA="--plan N" KH2RW_GUMMI_VIEW=700:8000 gummi.sh ghN 1100`.

| Run | Hits (`gummi_hit`) to tick 9582 |
|---|---|
| `gs5` (T1330) | 140 |
| `gh5` | 143 |
| `gs38` (T1330) | 183 |
| `gh38` | 188 |

- `ht38` used a temporary log line, since removed: 309 shots took a target within 120 seconds. The most-taken enemy
  was taken 21 times.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main --bins --no-deps: no finding in the changed files. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] FUN_1401e7030 (targetable) is read as "not destroyed and not gone".
- [I] The turn's axis is the cross of the direction and the way to the target, by Rodrigues; the exe builds the same
  axis-angle matrix.
- [I] The muzzle's place leaves out the ship's bank and roll (T1330).
- [I] The pools' slot limits (0x80 or 0x100 per kind) are not kept.

## Verdict

PASS at build and run level. NOT RUN against the game.

## Next

The plain-gun lasers and guns (FUN_1401f1110, FUN_140218630 for kinds 0x49..0x4b, FUN_140219210 for 0x47/0x48).

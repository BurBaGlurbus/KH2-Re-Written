# T1338: Gummi lock-on reticle and its screen units (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1337 (missile guns and the lock-on). |
| **Build/source identity** | local main after d7dd647c; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- FUN_140219470 projects the target (FUN_1401e6e90, FUN_1401abdc0) and subtracts DAT_1405b59f0/f4 (28672, 29440).
  It passes the result straight to the reticle sprite's place (FUN_1401f3f10: +0x1b4/+0x1b8).
- The reticle is FUN_1401f3460(sys, 5, 9): SEQD 5, group 9 of the flight's sprite set (FUN_1401f3270,
  `gumibattle/sprite/<lang>/sprite.bar`). It is made for each new target. The old one is faded over 8 ticks
  (FUN_1401f3dd0) from a ring of two (DAT_140af8080, DAT_140af807c).
- Since the sprite takes the same numbers as layout places, the screen there is in layout units (512 by 416, from the
  top left), not 1/16 pixels. FUN_140219900's limit of 40000 squared (DAT_1405b59f8) is then 200 layout units.
  T1337 read it as 12.5 pixels.

## What changed

- `screen` in the flight gives a place in layout units, from the flight's own view. The horizontal field of view spans
  512 units and the vertical one 416, as the 2D layer is laid over the 3D view. The lock-on compares those places.
- The flight keeps the target's place on the screen (`lock_screen`).
- `visual::gummi_hud::FlightHud::reticle` makes SEQD 5 group 9 for each new target and moves it to that place each
  frame. It removes the reticle when the target goes.

## Runs

Release build of the rewrite, private run folder outside the checkout, route 1 level 1, `--plan 6` (both missile
guns), timeout 220 s.

| Run | Screen units | Locks (taken) | Hits | Destroyed | Score |
|---|---|---|---|---|---|
| mg6 (T1337) | 1/16 pixel | 5 (4) | 5 | 4 | 815 |
| mh6 | layout units | 180 (144) | 153 | 110 | 56573 |

- The `gummi_lock` lines show the lock-on taking an enemy, then, 10 ticks later, often letting it go when no enemy is
  within reach on the screen. That follows FUN_140219470 with the ship's +0x140c bit 9 clear.
- Run mi6 (short, captures at 645..708) shows red arcs about a target on the screen. That target was not identified,
  so the reticle is NOT RUN as a check.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main -p visual --bins --lib --no-deps: no finding in the changed files. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The screen units: read from the sprite taking the projected place directly. The exe's projection matrix was not
  read.
- [I] The reticle sits at the enemy's place. FUN_1401e6e90 may give a lock point of its own.
- [I] The old reticle goes at once instead of fading over 8 ticks.
- [I] The ship's +0x140c bit 9 is still taken as clear.

## Verdict

PASS at run level; NOT RUN against the game.

## Next

What sets the ship's +0x140c bit 9 (it would keep a target), and the reticle's fade.

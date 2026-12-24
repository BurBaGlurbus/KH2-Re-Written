# T1345: Gummi lock-on keeps its target while firing; the reticle's place and release (#142, #209)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode); the lock-on items of #209. |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | T1337 (missile guns and the lock-on), T1338 (reticle). |
| **Build/source identity** | local main after 4ea591e8; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- The ship's +0x140c bit 9 is written by the ship's mode updates (FUN_1401fd040, FUN_1401fd720, FUN_1401ff100) right
  after the fire button: it is FUN_1401fb580 on the ship's parts. That is true when a gun part (kind 1,
  FUN_140229c50) has a block whose +0x9c bit 0 is set (FUN_1402028c0, FUN_1401f2460: the block's fire request), or
  when a kind-0xd part's own test (its vtable +0x40) says so.
- FUN_140219470 takes a new target only when bit 9 is clear, or the current target is gone (DAT_140af8070 zero) or
  dead (FUN_1401e6fd0, +0x1fc bit 0). So while the guns still have a fire request, a living target is kept.
- The reticles' ring (DAT_140af8080, two slots) has its index (DAT_140af807c) stepped by 2 and set to 0 once it
  reaches 2 (`ADD EAX,EDI; CMP EAX,EDI; CMOVGE EAX,R15D` with EDI = 2, R15 = 0). Only slot 0 is ever used. On a new
  target the old reticle is turned to group 8 (FUN_1401f3dd0) and then deleted from slot 0 in the same tick, so it
  goes at once. T1338's "fades over 8 ticks" was a misreading: the 8 is the sprite's group (+0x1b0), not a time.
- When the target goes with none to follow, the reticle is turned to SEQD 5 group 8 and stays placed at the last place
  (DAT_14072de00) until that group ends (FUN_1401f36e0 sets +0x1d0 bit 0, FUN_1401f3b30 then reads it as gone, and
  FUN_140219470 deletes it).
- The projection: both FUN_140219900 and FUN_140219470 project with the camera's matrices (FUN_14019ce40(1),
  FUN_14019cfc0(1), FUN_1401abdc0) and take DAT_1405b59f0/f4 (28672, 29440) off. The gummi sprite placer
  FUN_1401f3e10 takes the same projection and takes DAT_1405b1cf8/fc (1792, 1840) off, as many field routines do
  (FUN_1401602a0, FUN_140170450, FUN_140438070 ...). The screen struct (FUN_14019dc50, FUN_1404748b0) puts the middle at
  2048 (DAT_1405b2c08). So the PC projection is in whole layout units about 2048, and 28672/29440 are the PS2's
  sixteenths of a pixel.
  - In FUN_140219900 both places lose the same numbers, so the distance (limit 40000 squared, DAT_1405b59f8) is in
    layout units: 200 units, as T1338 had it.
  - FUN_140219470 hands the reticle (FUN_1401f3f10, +0x1b4/+0x1b8, copied to the layout place +0x19c by
    FUN_1401f36e0) the projected place less 28672/29440. From a layout place that is 26880 left and 27600 up: off
    the screen.

## What changed

- `gummi_flight.rs`: the flight keeps `firing`, set after the fire button from the gun blocks' requests. `lock_on`
  keeps a living target while it is set. `RETICLE_OFFSET` (1792 − 28672, 1840 − 29440) is added to the target's
  layout place before the HUD gets it, as the exe hands it.
- `visual::gummi_hud::FlightHud::reticle`: a new target removes the old reticle at once; a target let go with none to
  follow plays group 8 at the reticle's last place and the reticle goes at its end.

## Runs

Release build, private run folder outside the checkout, route 1 level 1, `--plan 6` (both missile guns), timeout 220 s.

| Run | Lock lines | Let go (none to follow) | Destroyed | Score |
|---|---|---|---|---|
| mh6 (T1338) | 180 | 36 | 110 | 56573 |
| lk1 | 168 | 32 | 115 | 60352 |

- lk1 reached the goal and the result (tick 9582).
- The captures at 1500/1503 show the missiles and their trails and no reticle, as the exe's place puts it off the
  screen.

## Checks

- cargo build --release -p main --bin KH2RW --locked: PASS.
- cargo fmt on the changed files: PASS.
- Compared with the installed game: NOT RUN. Whether the PC game shows a lock-on reticle at all needs a look in the
  game with a missile ship; by the exe it does not.

## Uncertainty

- [I] The screen struct's size values (FUN_14011c150 +0x38/+0x48/+0x18) are read at run time and were not seen. The
  conclusion that the projection is in whole units rests on FUN_1401f3e10 and the field routines taking 1792/1840 off
  the same projection.
- [I] Part kind 0xd's test is not built (no part of that kind is known in the flight yet).
- [I] The target's place is its middle; FUN_1401e6e90 takes its first type-3 collision shape's point when it has one.

## Verdict

PASS at build and run level; NOT RUN against the game.

## Next

A look in the installed game with a missile ship (plan 6 or a ship with 0x1f9/0x1fa): reticle on screen or not.

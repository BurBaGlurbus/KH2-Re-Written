# T1337: Gummi missile guns (0x1f9/0x1fa) and the lock-on (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1330 (gun blocks), T1335 (bomb guns), T1336 (damage factor). |
| **Build/source identity** | local main after 3e000968; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- FUN_140201140 builds the missile guns through FUN_1402031d0 (gb::GUN, FUN_1401f2380). Each first calls
  FUN_140219c80, which turns the lock-on on (DAT_140af8014).

  | Part | Record | Kind | Blocks (place from the part, turn about Y) | Burst |
  |---|---|---|---|---|
  | 0x1f9 | 12 | 0x47 | (0,0,0) 30° (DAT_1405b50a0); (-10,0,0) -30° (DAT_140623c88, DAT_1405b50c4) | 1 every 40 ticks (DAT_1405b53a4) |
  | 0x1fa | 13 | 0x48 | (10,0,0) 60° and 20° (DAT_140623bb4, DAT_1405b50a4, DAT_1405b22ec); (-10,0,0) -20° and -60° (DAT_1405b22f0, DAT_1405b50c8) | 1 every 60 ticks (DAT_140623bd4) |

  The record's damage is the part's attack. FUN_1401f2680 gives each block a wait before its first shot (the gun's
  reload). That wait is a counter for its kind, which then steps on: DAT_140af059c by 2 (DAT_140623b18) for 0x47,
  DAT_140af05e8 by 4 (DAT_140623b90) for 0x48. FUN_140202750 sets both to 0.
- FUN_1401f0c50 makes kinds 0x47/0x48 with FUN_140219210 (gb::PLAYER_SEARCHING, vtable 0x1405b59a0, base gb::MISSILE
  FUN_14023d7b0). It plays 0xf369f (FUN_1401f62c0). On the shared random number (DAT_140783ca0 `* 0x10dcd`, scaled by
  DAT_1405b4d30) it picks three things:
  - a circle angle of `n · 2π − π` (DAT_140623ba4, DAT_140623b78);
  - a step of `(n · 3 + 2)` degrees a tick (DAT_1405a9cb8, DAT_140623b18, DAT_1405b15b4);
  - the step's sign, reversed when `n < 0.5` (DAT_140623a4c, DAT_140623c48).
- FUN_14023e060 copies the record to +0x44, so the speed is +0x74 and the growth +0x50, the life +0x78 and the touch
  reach +0x58. It sets the alpha +0x7c to 1 and the flags to 0x1100. FUN_14021a250 sets the turn limit +0xa0 to the
  record's +0x20 in radians: 2° for record 12, 4° for record 13.
- FUN_140219c90 runs each tick:
  - With a lock-on target (DAT_140af8070), the missile aims at it. With none, it aims at the field's place
    (FUN_1401e9830) + 2000 along the field's forward axis (FUN_1401e97f0, DAT_140623c18) + the field's up axis ·
    1000 (FUN_1401e9860, DAT_140623c08), turned by the circle angle about the forward axis (FUN_140217e00). The angle
    then steps on and wraps (FUN_1403b6f20).
  - Kind 0x47 with a target (flag 0x1000) heads straight at it. Otherwise the way turns toward the aim by at most the
    turn limit (FUN_140217fa0). The limit grows by record +0x24 degrees a tick, which is 0 in both records.
  - Then it moves, speeds up and ages. Over the last 16 ticks (DAT_140623bc4) the alpha is the life / 16
    (DAT_1405a9c9c). Its life ending removes it.
- FUN_14021a000 is the hit: only the lock-on's target, against the missile's reach (FUN_140217590 shape 3, +0x58),
  through FUN_140214190. With no target a missile hits nothing.
- Looks:
  - FUN_14023e270 starts the element of category 0x1_0000_0000 and the kind's bit (0x400 / 0x800). It is turned to
    the missile's way once (FUN_140218330). FUN_14021a440 draws it at 2 for 0x47 and 1 for 0x48, and gives it the
    rail's list (FUN_1401f0160).
  - FUN_14021a150 moves the element each tick.
  - FUN_14021a290 runs on a hit. A hit that hurts (result 2) starts category 0x4_0000_0000 at 2. One that does not
    (result 3) starts 0x20_0000_0000 at 1. A kill starts nothing.
- The lock-on, FUN_140219470, runs each tick:
  - Its wait (DAT_140af8078) counts down.
  - Once the wait is over, FUN_140219900 picks a target. It may also pick while the target is kept, unless the
    ship's +0x140c bit 9 is set. It takes the living enemy nearest the ship on the screen:
    - within 2000 of the ship (+0x468, DAT_140623c18);
    - with a lock shape (FUN_1401e7b10);
    - projected by FUN_1401abdc0 and compared squared, under 40000 (DAT_1405b59f8).
  - The screen offsets DAT_1405b59f0/f4 (28672, 29440) are a 512 by 416 frame in 1/16 pixels.
  - A new target restarts the wait at 10 (DAT_140623bb4) and swaps the reticle sprite (FUN_1401f3460 layout 5,
    sequence 9).
  - A target that dies, leaves the reach or loses its shape is let go.

## What changed

- `gummi::ship::gun_blocks` builds 0x1f9 and 0x1fa with each block's offset (`GunSpec::offsets`). `missile_stagger`
  gives the waits before each block's first shot.
- `gummi::ship::Missile`: FUN_140219210/FUN_14023e060 and FUN_140219c90. Also `LOCK_REACH`, `LOCK_SCREEN_SQ` and
  `LOCK_WAIT`.
- `gummi::enemy::Script::shot_at`: one enemy's hit.
- The flight:
  - It turns the lock-on on with a missile gun and runs it each tick (`lock_on`). The screen is the flight's view
    scaled to a 512-wide frame in 1/16 pixels.
  - It fires missiles from the missile blocks, with the launch sound.
  - It hits only the target, then steers, moves and ages each missile. A `gummi_lock` line is logged at each target
    change.
- The effects start each missile's element with its turn, scale and the rail's list, and the hit effects.

## Runs

Release build of the rewrite, private run folder outside the checkout, route 1 level 1.

- A plan scan (9 s runs of plans 0..26 before it was stopped) found the missile guns on plan 6 (both: 2 blocks of
  record 12, 8 of record 13), on plans 13, 15, 16 and 22 (record 12) and on plan 25 (record 13).
- mg6: plan 6, timeout 220 s, captures at ticks 1500/1503/3000/3003.
  - The start line lists the guns at their offsets and turns: record 12 at (0,-5,0) and (-10,-5,0), turned ±30°;
    record 13 in pairs at ±10 from the part, turned ±60° and ±20°. Damages are 188 and 235 after the factor (attack
    -6).
  - 5 `gummi_lock` lines: enemies 108, 249, 261 and 382 taken, and one let go.
  - 5 hits, 4 destroyed, score 815, last hit at tick 8492.
  - The captures show the missiles' elements with their ribbons. With no target, they loop about the point ahead.
- The low kill count follows from the lock-on: it takes only an enemy almost behind the ship on the screen, and
  only a target can be hit. It depends on the screen-scale reading below.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main --bins --lib --no-deps: no finding in the changed files. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The screen scale (the main open point: it sets how often the lock-on takes anything): the rewrite's own view (horizontal field of view) scaled to a 512-pixel frame of 1/16
  pixels. The exe's projection matrix (FUN_14019ce40/FUN_14019cfc0) was not read.
- [I] The ship's +0x140c bit 9 is taken as clear, so the lock-on may move to a nearer enemy every 10 ticks.
- [I] FUN_1401e7b10's lock-shape test is taken as passed by every living enemy.
- [I] A missile that hits is removed at once. The exe's base update would keep it for record +0x20 ticks, harmless.
- [I] The field's place is the rail frame's origin, and its forward and up axes are the field's +Z and +Y.
- [Not built] The reticle sprite and the missile's alpha fade on its element.
- [U] When FUN_14021a3b0 (category 0x8_0000_0000) plays.

## Verdict

PASS at run level; NOT RUN against the game.

## Next

The reticle sprite (layout 5, sequence 9 of the flight's 2D file), and the ship's other ability numbers.

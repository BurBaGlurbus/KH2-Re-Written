# T1335: Gummi bomb guns (0x1f3..0x1f5) (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode). |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1330 (gun blocks), T1334 (player shot looks). |
| **Build/source identity** | local main after 2614a294; installed Steam KH2FM PC exe, selected source validated at the runs. |

## What the executable does

- FUN_140201140 builds the three bomb guns as plain gb::GUN blocks (FUN_1401f2380) at the part's place, along -Z:

  | Part | Missile record | Kind | Burst (FUN_1401f2620) | Random tip (FUN_1401f2610) |
  |---|---|---|---|---|
  | 0x1f3 | 9 | 0x49 | 2 shots, 14 ticks apart (DAT_1405b539c) | 5° |
  | 0x1f4 | 10 | 0x4a | 1 every 36 ticks (DAT_1405b53a0) | none |
  | 0x1f5 | 11 | 0x4b | 1 every 36 ticks | none |

  The record's damage field (+0x18) is set to the part's attack (part +0x550 +6).
- FUN_1401f1b20 with flag 0x10 tips the direction at random. The tip is `n · 2^-32 · 5` degrees about X, then the
  roll is `n · 2^-32 · 360` degrees about Z. The random number is the game's shared one (DAT_140783ca0 `* 0x10dcd`).
  The result is turned onto the direction.
- FUN_1401f0c50 makes kinds 0x49..0x4b with FUN_140218630 (gb::PLAYER_BOMB, vtable 0x1405b5948). That plays
  0xf36a0 (FUN_1401f6290) and sets flags 0x3d. FUN_14023d4d0 copies the record:
  - speed +8, life +0x10;
  - touch reach +0x14;
  - blast ticks +0x20 and blast reach +0x24 (records 9..11: 150, 400 and 500).
  The bomb starts at the muzzle with no lead.
- Each tick, FUN_14023d160 does the following:
  - A flying bomb touching an enemy's shapes within its reach (FUN_140218a60) sets flags 0x500. Its life becomes the
    blast's ticks.
  - The blast's start (FUN_140218d90 -> FUN_14023d5b0) clears the speed. It frees the bomb's own look and starts the
    blast element (category 0x10_0000_0000 and the kind's bit) at the bomb, drawn at 2 (DAT_140623b18).
  - While flag 0x400 holds, FUN_140218900 hurts every enemy within the blast reach through FUN_140214190. For this
    record kind (4), the damage is the attack times the tick times FUN_1401ffb20's factor.
  - FUN_14023d010 then moves the bomb and ages it. At a blast's end, flag 0x400 is cleared. At a flying bomb's end,
    flag 0x20 fades it (FUN_140218c60) with no blast.
- Looks:
  - Kind 0x49 is an entry in a 0x100-point list of element 5 (FUN_140218870), look 0x5000080 (FUN_140218dd0).
    A fading one loses 10 alpha a draw (FUN_140218be0).
  - Kinds 0x4a/0x4b each start their own element (FUN_14023d6e0, category 0x1_0000_0000 and the kind's bit). It
    follows the bomb, is turned to its way and drawn at 0.2 (DAT_1405aaa3c).
- The search shots' maker FUN_140221970 plays 0xf369d (FUN_1401f62d0) for each shot. The flight played 0xf3752, the
  sound of kind 0x26, which the ship's guns do not make.

## Changes [Rewrite]

- `gummi::ship`:
  - `gun_blocks` returns a `GunSpec` (kind, record, directions, burst, tip) and covers 0x1f3..0x1f5.
  - New: `Bomb` with `BombState`, `spread`, and `lcg_next` (the shared random number).
  - `MissileParam` gains `p1`.
- `gummi::enemy::Script` gains `touches` and `blast`.
- `main::gummi_flight`:
  - Bomb blocks fire `Bomb`s with the tip and the bomb sound.
  - Each tick, each bomb's touch or blast runs before it moves. The blast hits count as hits (score and log).
  - The search shots' sound is now 0xf369d. The hit sparks use the shared random number.
- `gummi_flight/fx.rs` draws the 0x49 list, the 0x4a/0x4b elements and the blasts.

## Runs

Release build of the rewrite, private run folder outside the checkout,
route 1 level 1 with `--plan N`, timeout 220 s, captures at ticks 3000/3006.

| Run | Ship | Bomb gun | Blasts | Hits | Destroyed | Score | Last hit tick |
|---|---|---|---|---|---|---|---|
| bf8 | plan 8 | 0x1f3 (record 9, point list) | 49 (all kind 0x49) | 815 | 131 | 43883 | 9478 |
| bf38 | plan 38 | 0x1f5 (record 11, own element) | 12 (all kind 0x4b) | 644 | 200 | 57723 | 9440 |

An earlier run of plan 38 on the build before this change (gh38, which had no
0x1f5 gun) destroyed 49. Short captures of plan 8 (pb8) show
the 0x1f3 bombs drawn and their blasts as orange rings at the enemies. A
plan scan over plans 0..70 found the ships that carry each kind: record 9 on
plans 8, 11, 12, 17, 37, 42, 66; record 10 on 5, 23, 70; record 11 on 25,
38, 56.

## Checks

- cargo build --release -p main --locked: PASS.
- cargo clippy -p gummi -p main --bins --no-deps: no finding in the changed files. Other threads' files still have four.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [U] FUN_1401ffb20's factor (1 + the ship's ability sums / 100, between 0.1 and 10) is taken as 1. The search
  shots' damage takes it as 1 too.
- [I] An enemy's shapes are taken as the flight's usual reach times its scale. The map collision (FUN_140171160 type
  0xf) that also sets off a bomb is not tested.
- [I] The tip's frame: the rewrite tips about the axis normal to the direction and the world's up, then rolls.
- [I] The 0x4a/0x4b elements' fade at a life's end (FUN_1402be630) is taken as a stop.
- [I] The shared random number starts at 1.

## Verdict

PASS at run level; NOT RUN against the game.

## Next

The missile guns 0x1f9/0x1fa (gb::PLAYER_SEARCHING, kinds 0x47/0x48). They need the flight's lock-on target
(DAT_140af8070). Also the ship's ability factor.

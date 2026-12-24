# T837 — Gummi flight: the ship's HP from its blueprint, and its destruction; calls 3:18, 3:69, 3:80 (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T837 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 17) |
| **Prerequisites** | T835 (enemy shots, `Ship::hit`) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125l` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- the HP sum FUN_14052e5d0 and the ship's set-up FUN_1401fb8b0 (`r17a`);
- the table readers FUN_140528fb0 / FUN_140528c90 (`r17b`), their loaders (`r17c.txt`, `r17d`: `gumibattle/decogumiparam.bin`, FUN_1405293d0 for `gumimenu/gumiblockdata.bin`);
- the HP shares (`r17e.txt`: 0.1, 0.4, 0.3);
- the calls 3:69, 3:80, 3:2, 3:18 (`r17f`).

The private copies of the tables are in the session scratchpad (`named_dump`).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g18.out` / `g18.err` (planset 0), `g19.out` / `g19.err` (planset 23).

## What the original does

- **The ship's HP** (FUN_1401fb8b0 → FUN_14052e5d0 on the chosen ship, DAT_140aef488 / 4b0 / 4d8):
  - The HP is the sum over the blueprint's blocks.
  - The blueprint counts its blocks at +8 and +0xa and keeps them 4 bytes each from +0xd8's offset. A block's first byte is a `gumiblockdata.bin` record (0x80 bytes after a u32 count), whose +2 is the block's kind.
  - The kind's `decogumiparam.bin` record (0x40 bytes) has the HP at +4.
  - A block of kind 0x269 makes the HP 1. FUN_140225d00 keeps the HP at least 1.
- **Damage** (FUN_140225e60). Under 0.1 of the maximum is a light hit (kind 2), from 0.4 a heavy one (4), else 3. At 0 the ship is destroyed (flag 0x10, FUN_14020fdc0(6)). FUN_140226260 warns at 0.3 of the maximum.
- **Calls:**
  - 3:18 (FUN_1401e7110) copies the facing (obj+0x28) to obj+0x48, sets its fourth lane to the value given, and answers it;
  - 3:69 (FUN_1401e6c20) answers the place in the rail's frame;
  - 3:80 answers the spawn block's +0x14.
- **3:2** calls the object's own method through a jump table (FUN_1402268c0) and is not built.

## Changes

- `data::gummi_table::blueprint_hp` (FUN_14052e5d0 over the three tables).
- `gummi::ship::Hp`: the HP, the hit kinds, the low-HP test; `Ship::hit` destroys the ship at 0 (state Dead).
- `gummi_flight`:
  - `--ship <n>` takes `gumimenu/planset.bin` entry n (0 by default) as the ship, since the chosen ship is not read;
  - the HP comes from that blueprint;
  - a destroyed ship ends the flight with no result handed back (`gummi_ship_destroyed`).
- `gummi::script`: 3:18, 3:69, 3:80; `Frame::to_rail`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 flight, planset 0 (`g18`) | PASS. The HP was 177. Three shots struck (light hits), leaving 147. The flight reached the goal. |
| The same with `--ship 23` (a one-block blueprint, HP 1; `g19`) | PASS. The first shot to strike (tick 1,205) made a heavy hit with the low-HP warning on, destroyed the ship and ended the flight; no goal. |
| Another enemy type runs | NOT RUN: the others still need 0:4, 0:5, 0:7, 0:23, 3:2, 3:6, 3:11, 3:25 … (`g18.err`) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The chosen ship (a saved blueprint in DAT_140aef488..) is not read; `planset.bin` entry 0 stands in. Which preset a new game's slots hold is not known.
- [U] What the object's update does with obj+0x48 (3:18's direction and value) is not traced, so it does not move the enemy.
- [I] 3:69's rail frame is taken as orthonormal.
- The destroyed ship's screens are not built.

## Verdict

PASS for the slice: the ship has its blueprint's HP and can be destroyed.

## Next

#142:
- the table-0 vector calls (0:4, 0:5, 0:7, 0:23) and 3:6 / 3:11 / 3:25, so a second enemy type runs;
- the saved ship's blueprint;
- the object's movement by obj+0x48;
- drawing the enemies.

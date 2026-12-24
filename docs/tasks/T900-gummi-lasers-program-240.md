# T900 — Gummi flight: lasers and ring lasers drawn by program 240; enemy shots held near the rail and faded (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T900 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (Gummi thread, 2026-11-26) |
| **Prerequisites** | T872 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/gummi-900` off local main 81dfb285 |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\gummi-20261126\out\`:
- `g900a.txt`, `g900c.txt` (program table records 239..242 at 0x14077e4b0.., 0x50 bytes each: name, update +8, draw +0x18, create +0x30; names "pppRyjMegaBirthUserCtrl2" (240) and "pppE?DrawShipoly" (241));
- `g900b\` (240: draw FUN_1404db5e0, create FUN_1404db640, the model loop FUN_1404e3880, the sprite loop FUN_1404e2c90; 241: update FUN_1404b9c00, draw FUN_1404b9260, create FUN_1404ba790, FUN_1404ba8c0, destroy FUN_1404baa40; the shot pools FUN_14021ea80 / FUN_14021f7c0 / FUN_1402209c0 / FUN_140222100);
- `vt\` (gb::ENEMY_SHOT / ENEMY_LASER / ENEMY_RING_LASER vtables and slots, the base update FUN_14023d8d0);
- `g900h\`, `g900k\` (cross product FUN_140142120, rotation FUN_140141320 / FUN_1401aadc0, vector × matrix FUN_14013f900, the makers FUN_14021e660 / FUN_14021f410 / FUN_140220690, kind dispatch FUN_1401f0c50, rail update FUN_1401e8a30);
- `g900i.txt`, `g900j.txt`, `g900n.txt`, `g900u.txt` (constants).

Run: `%USERPROFILE%\kh2-issues-out\gummi-20261126\g900*` (route 1-1, captures 495/510/530/600; recipe `run900.sh`).

## What the original does

- **Program 240** (pppRyjMegaBirthUserCtrl2) reads the instance's matrix list (DAT_140b60270 / 278, the list FUN_1402bebd0 hands it). Its draw does two loops over the list:
  - FUN_1404e3880: the model of key +0x10 (colour +0x14..+0x17) at each entry's whole matrix. The first three rows are scaled by the look's size (byte 3 · 0.1). The result goes through DAT_142b0ef20 (ede0 · view);
  - FUN_1404e2c90: the shape of key +4 (colour +8..+0xb) as a sprite at each entry's place. This loop steps the look's frame as 239 does.
  - In both loops a set entry's alpha replaces the colour's alpha for the entries after it.
  - An entry with alpha 0 is skipped. The float 1.0 marks an entry that was never set (drawn plain).
- **The enemy shots' pools** each start one element with a list:
  - kind 0x21, gb::ENEMY_SHOT: FUN_14021ea80, element 7, 0x300 points;
  - kind 0x22, gb::ENEMY_LASER: FUN_14021f7c0, element by category | 8, 0x200 matrices;
  - kind 0x24, gb::ENEMY_RING_LASER: FUN_1402209c0, element by category | 0x10, 0x80 matrices.
  - The bomb (0x23, gb::ENEMY_BOMB) and homing shot (0x25, gb::ENEMY_HOMING) are allocated one by one, with no pool list.
  - The ship's own weapons (gb::PLAYER_SHOT, FUN_140222100) have five pools of their own, of kinds 0x40 / 0x41 / 0x42 / 0x43 / 0x56.
- **A laser's entry** (FUN_14021fad0, each tick):
  - the rows are side = direction × (0, 1, 0), up = side × direction (FUN_140142120 is a × b; no normalising), then the direction;
  - the side and up rows are rolled by +0x9c (FUN_1401aadc0: rows (c, s), (−s, c) times the matrix);
  - the roll then grows by dt · 0.17453292 (10°) and is wrapped (FUN_1403b6f20);
  - the place goes in row 3, with the look at +0x3c. The first look is 0x04000080 (FUN_14021fdd0: alpha 0x80, size 0.4).
- **A ring laser's entry** (FUN_140220c60) has the same axes with no roll. Its first look is 0x80 (FUN_140220e90). The size byte is sin(+0x9c) · 25, and the angle grows by dt · 0.08726646 up to π/2.
- **The fade.** When the life is 10 or less, the alpha byte is (int)(+0x7c · 128). This is the same rule as kind 0x21's points (FUN_14021f140).
- **The base update FUN_14023d8d0** is shared by the three kinds:
  - move, speed += dt · accel, life −= dt;
  - at life ≤ 10, a shot whose maker set +0x80 bit 5 stays at life 10 while its squared distance to the rail's place (rail object +0x9c, the position FUN_1401e8790 writes) is under 9,000,000. Once out of reach it sets bit 13 and fades. +0x7c = life / 10 from then on.
  - The makers FUN_14021e660 (0x21, flags 0x28), FUN_14021f410 (0x22, 0x20) and FUN_140220690 (0x24, 0x20) all set bit 5, and +0x9c = 0.
- **The draws write the looks back** into the object's list, so the frame steps and a cleared alpha carry to the next tick.

## Changes

- `effect::user_ctrl`: program 240 (`BEAMS`) runs as a create-and-draw program. `UserSegment` gets `axes` (rows 0 and 1). The Xemnas crowd's 242 list passes zeros, since 242 reads only the direction and the place.
- `gummi::ship::Shot` gets five fields: `look`, `turn`, `hold`, `released` and `fade`. New items:
  - `enemy_look` and `enemy_holds` for each kind;
  - `tick_enemy(dt, anchor)`, the FUN_14023d8d0 life rule;
  - `point_look`, `laser_beam`, `ring_beam`, with `Beam` for the matrix entry.
- The flight's enemy shots use `tick_enemy` with the rail frame's position as the anchor.
- `gummi_flight::fx`:
  - kinds 0x21 / 0x22 / 0x24 are pools: one element each, started once, fed a list each tick (capped at 0x300 / 0x200 / 0x80);
  - after the effects step, the looks the draws stepped are copied back into the shots;
  - only 0x23 and 0x25 still start an element per shot.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p effect -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| Route 1-1 autoplay (`g900`) | PASS: no `effect_unsupported` (`g48` logged program 240 at tick 489). Lasers show at ticks 495–600 as glowing sprites with short beam models. The run reached the goal at tick 8817 with 6 ship hits, the same as `g48` |
| Ring lasers (0x24) seen | NOT RUN: route 1-1 fires none |
| Side by side with the installed game | NOT RUN |
| Unit tests | NOT RUN (none added; the project keeps its suite small) |

## Uncertainty

- [I] Held shots live longer than before T900. Route 1-1's lasers (life 180) now stay until they are 3000 units from the rail's place. The hit count did not change in this run.
- [U] The +0x80 bit 1 ("local") case measures from the origin. No enemy shot sets it, so it is not modelled.
- [U] The bit 10 path of the feeds (kind 0x21's second list, element 0xd, and the laser's element 0x40 point list) is not modelled. Its setter was not traced.
- [U] Program 240's draw-state bits (key +0x18 / +0x19, and the model descriptor flags built from the model's first byte) are not modelled.
- [U] The bomb and homing makers' flags were not read, so these shots keep the plain life rule.

## Verdict

PASS for the slice.

## Next

#142:
- program 241 (the homing shots' trail; a ribbon of 4..0x80 points, a 27 KB update and draw);
- the flight HUD and the goal / clear sequence (GOAL_EVENT, `gummi-spec.md` §2.6);
- the ship model and its effects 0..6.

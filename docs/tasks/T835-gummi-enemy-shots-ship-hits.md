# T835 — Gummi flight: enemy shots fly and strike the ship; six more script calls (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T835 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 16) |
| **Prerequisites** | T833 (paths, gun timing) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125k` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- gb::ENEMY_SHOT's table and methods (`r16a.txt`, `r16b`): the shared start FUN_14023e060, the step FUN_14023d8d0 (through FUN_14021ec90), the hit test FUN_14021ee20;
- the ship's hit FUN_1401ff340 and its HP FUN_140225e60 / FUN_140226260 / FUN_140225f00 / FUN_140225d00 (`r16c`, `r16d`, `r16f`); FUN_140205fe0 (`r16g`); the matrix row FUN_1401404c0 (`r16h`);
- the calls 3:66, 3:96, 3:129, 3:132 (`r16i`);
- the ship's HP sum FUN_1401fb8b0 (`research\issues-20261102\gummi142\fly1\ship`).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g16.out` (shots), `g17.out` / `g17.err` (with the new calls).

## What the original does

- **The enemy shot** (gb::ENEMY_SHOT). FUN_14023e060 sets the shot's place, its direction (normalised) and its missile record. Each frame FUN_14023d8d0 moves it by direction × frame time × speed, adds the acceleration to the speed and takes the frame time off its life; it ends when its life is under 0.
- **Striking the ship.** FUN_14021ee20 tests the shot's sphere (the record's size) against the ship's shields, then its body. FUN_1401ff340 does nothing while the ship's invincibility runs (flag 0x20). Otherwise it starts the invincibility (playerparam +0x6c) and takes the record's damage off the HP (FUN_140225e60). HP at 0 or below destroys the ship (flag 0x10).
- **The ship's HP** (obj+0x570) is the sum over the chosen ship's blocks (FUN_1401fb8b0 → FUN_140205fe0 → FUN_14052e5d0, FUN_140225d00).
- **A path's formation offset** (FUN_140214e90): FUN_1401404c0 writes only the first row of an identity matrix (up × direction, normalised). The offset's y and z are added unturned. This corrects T833's frame.
- **Calls:**
  - 0:16..0:18, the shared random generator (as the field's);
  - 3:66, the object's place (FUN_1401e6ba0) in a 16-byte cell;
  - 3:96, the object's +0x48 scaled by 0 (FUN_1401e7240);
  - 3:129, a motion queue entry (FUN_140216ab0).
- **3:132** calls the motion player's own method through a jump table (FUN_140216870) and is not built.

## Changes

- `gummi::ship::Ship::hit`: the invincibility check and start, and the hits and damage taken.
- `gummi::path`: the formation offset as FUN_1401404c0 / FUN_14013f900 turn it.
- `gummi::script`:
  - calls 0:16, 0:17, 0:18, 3:66, 3:96, 3:129;
  - `Frame` carries the shared random generator;
  - the call answers its place in a cell the interpreter reads (`Host::peek`).
- `gummi_flight`:
  - each volley makes an enemy shot from its missile record (speed from the weapon);
  - shots fly every tick and strike the ship within the shot reach;
  - logs `gummi_ship_hit`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g16`) | PASS. 148 shots flew; 3 struck the ship (ticks 1,205, 7,871 and 8,092; 10 damage each, 30 in all). The ship's shots struck 108 times. The flight reached the goal. |
| With the new calls (`g17`) | PASS, no fault. No further program became runnable; the others still need calls such as 3:2, 3:18, 3:69, 3:80, 3:132 (the list in `g17.err`). |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The ship's HP is not read (the chosen ship's blocks), so the ship is not destroyed; damage is counted. The shields, the HP's hit kinds (2/3/4) and the low-HP warning are not modelled.
- [I] Where a shot leaves the enemy and its direction: the object's matrix (obj+0x68) is taken as its facing for the model's -Z with +Y up. Enemies that turn to the ship then shoot at it.
- [I] A shot strikes within the ship shots' reach (100); the ship's bounds (FUN_1401fb350 over its blocks) are not read.
- [I] 3:66 does not turn a rail-relative object's place (FUN_1401e8140).

## Verdict

PASS for the slice: enemy shots fly and strike the ship, with invincibility after a hit.

## Next

#142:
- the chosen ship's HP, and its destruction;
- the shields;
- the next calls by use: 3:69, 3:80, 3:2, 3:18, 3:6, 3:11, 3:25, then 3:132;
- drawing the enemies.

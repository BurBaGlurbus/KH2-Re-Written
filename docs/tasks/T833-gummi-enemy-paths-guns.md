# T833 — Gummi flight: enemies on their spawn groups' paths, and their guns' timing (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T833 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 15) |
| **Prerequisites** | T832 (G_EX200's script on the interpreter) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125j` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- the path set-up at the spawn (`r15a`: FUN_140215770, FUN_1402157e0, FUN_1401e7000; `r15c.txt`: FUN_1401ef230's listing);
- the path's readers (`r15a`, `r15d`: FUN_1401eb1c0, FUN_1401eb340, FUN_1401ef650, FUN_1401eb500, FUN_1401eb6e0, FUN_1401eba00, FUN_1401eb460, FUN_140213ee0) and the curve FUN_1401ebc30 (`r15e`);
- the constants (`r15f.txt`) and the frame time FUN_140154430 (`r15g`);
- the sub-generator's path pick FUN_1401ec330 and the PATH records in FUN_1401efb50 (`r11f`, `r11a`);
- the gun: gb::GUN's update FUN_1401f0f00 and fire FUN_1401f1110 (`r15h.txt`), the muzzle FUN_1401f1b20 and the shot FUN_1401f0c50 (`r15i`), the record pick FUN_1401f0340 (`r14h`).

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g15.out` (before: `g14.out`).

## What the original does

- **Paths** (script table 2, gb::PATH, FUN_1401efb50). Each is a 0x1c-byte header: id, point count, flags, an offset, then the points' and the up vectors' places. The points are 0x14 bytes: place, distance along the path, speed scale. The up vectors are 0xc bytes. The next path starts 0x20 bytes per point further on.
- **Who gets one.** A spawn group's +6 names a path. FUN_1401ec330 gives its sub-generator the first path with that id. An enemy whose entry type is 3, 4, 8 or 13 (FUN_1401e7000) gets a follower at obj+0x460 (FUN_140215770), which keeps its formation offset (FUN_1402157e0).
- **Following** (3:4 → FUN_140215180 → FUN_140214e90; 3:9 → FUN_1402158e0):
  - The follower looks up its distance. FUN_1401ef650 binary-searches the points' distances; reaching the last segment ends the path. Otherwise it gives a straight fraction, or with flags bit 1 a walk along the curve in steps of 0.001.
  - The place is a Catmull-Rom curve through the points (FUN_1401ebc30, tangents half the neighbours' difference) plus the offset. The point before the first is read from the header's offset bytes.
  - The formation offset is turned by the frame of the direction and up vector.
  - The distance then grows (FUN_140213ee0 at frame time 1, under the threshold of 2): every other frame by twice the speed times the point's speed scale, and the looked-up distance is the mean of the old and the new.
  - 3:4 moves to the mean of the old place and the new one and faces along the path. 3:9 takes the new place and keeps its facing.
  - At the end both return 0, and G_EX200 leaves.
- **Guns** (gb::GUN):
  - A fire request (3:8) fires once if the gun has no burst. A burst gun (3:23) fires up to its count, one per delay.
  - Each fire is one shot, or with a spread (3:32) that many, turned about the object's up axis.
  - Kinds 0x21..0x25 take missile records 0..4 (FUN_1401f0340), with the weapon's speed.

## Changes

- `data::gummi_stage`: `Stage::paths()` (table 2) and `SpawnGroup::path` (+6).
- `gummi::path`: the curve, its direction, up vector and speed scale, the distance lookup, and a `Follower`.
- `gummi::enemy`: groups carry their path; a spawned enemy of a path-taking type gets a follower on the group's path.
- `gummi::script`:
  - 3:5 answers whether the enemy has a path; 3:4 and 3:9 move it along the path.
  - Weapons keep their burst timer and spread; `Scripted::guns` runs the gb::GUN timing and returns the shots fired.
- `gummi_flight`:
  - reads the paths and the path-taking types (`50gumientry.bin`) and the missile records 0..4;
  - logs `gummi_path_enemies` (every 30 ticks), `gummi_enemy_shots`, and where an enemy leaves.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g15`) | PASS for the slice. The scripted enemies moved along their paths (about 120 units a frame) and 112 of them left at their paths' ends. Their guns fired 148 shots (record 0: speed 15, life 180, damage 10). With the enemies passing the ship, the ship's shots struck 105 times and destroyed 23 enemies, against 3 hits and 1 destroyed in `g14`. No script fault. The flight reached the goal. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The enemy shots are counted, not flown: their flight (FUN_14021e660's class), their muzzle in the object's matrix (obj+0x68, FUN_1401f1b20) and their hits on the ship are not built.
- [I] A path with flags bit 0 is put in the current rail frame, as rail-relative groups are (FUN_1401e7580 / FUN_1401e8300 not traced).
- [I] The formation offset's frame is built as x = up × direction, y = direction × x (FUN_1401404c0 not traced).
- The enemies are still not drawn.

## Verdict

PASS for the slice: G_EX200s fly their paths, leave at the end and fire by their guns' timing.

## Next

#142:
- the enemy shots' flight and their hits on the ship (and the ship's HP);
- the remaining calls (3:96, 3:132, 3:129, 0:17 … by use);
- drawing the enemies.

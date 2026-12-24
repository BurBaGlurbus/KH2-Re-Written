# T832 — Gummi flight: G_EX200's object script runs on the field's interpreter (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T832 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 14) |
| **Prerequisites** | T826 (the stage script's zones, waves and enemies) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125i` |

Private evidence (outside the checkout):
- in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`: the calls G_EX200 makes and what they call (`r14g`), the spawn block's copy FUN_1401e74b0 and the weapon routines FUN_1401f26a0 / FUN_1401f2380 / FUN_1401f0340 (`r14h`), the record readers FUN_140227270 / FUN_1402272b0 (`r13h`);
- the call table's flags and targets, and the object entries: `research\issues-20261102\gummi142\fly2\vmtab.txt`, `traps3.txt`, `ent.txt`, `bdx_census.txt`;
- the gummi object's constructor FUN_1401e4220 (`fly2\vm`);
- G_EX200's listing (session scratchpad).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g14b.err` (which programs run), `g14.out` / `g14.err` (the flight).

## What the original does

- **The script.** A gummi object's model archive (`obj/<model>.mdlx`, named in `50gumientry.bin`) carries a type-3 object script. FUN_1401e4220 makes its instance with the field's FUN_1403e1730 (obj+0x3a0).
- **Calls.** The scripts call table 0 (the field's system calls) and table 3, the gummi calls (178 entries). Table 3's wrappers read the object through the work area's +4, which OBJ_INIT fills with the object it is given.
- **The spawn block.** FUN_1401ef230 copies 32 bytes of the spawn slot to obj+0x200 (FUN_1401e74b0); calls 3:73..3:79 read them. For G_EX200:
  - +0: what it does each frame;
  - +1: its weapon;
  - +2: shot count;
  - +4: speed (10 if none);
  - +8: first delay (30 if none);
  - +0xc: interval (60 if none).
- **G_EX200.**
  - **OBJ_INIT** starts motion 44. With a weapon, it makes one 50 units ahead along -Z (3:7: kind 33 at 15, or kind 36 for weapon 99), arms it (3:24), and sets its spread (3:32) and burst (3:23) by weapon number.
  - **OBJ_MAIN, each frame:** follow its path if it has one (3:5, then 3:4 or 3:9); kinds 1 and 2 face the ship (3:10); kinds 0 and 3 start motion 152 when no motion is set (3:39). It leaves (3:17) when its path ends.
  - **Shots.** After the first delay, every interval it fires its weapons (3:8 group 0), as many times as its shot count.
- **Weapons.** 3:8 marks each weapon of the group to fire (FUN_1401f26a0: +0x9c bit 0, and a burst restarts).

## Changes

- `data::gummi_stage::SpawnGroup::params`: each slot's obj+0x200 block, as FUN_1401ef230 builds it.
- `gummi::enemy`: an enemy keeps its block and a gone flag; a spawn names the enemy.
- `gummi::script`:
  - a gummi object's script on `enemy::script`. OBJ_INIT runs with the object, OBJ_MAIN every frame.
  - The 21 calls G_EX200 makes (`BUILT`): the block's fields, the motion id and queue, facing the ship, weapons with their arm/burst/spread settings, fire requests, leaving, and the path calls.
- `gummi_flight`:
  - reads the stage's enemies' scripts by `50gumientry.bin`;
  - runs each program whose every call is built (G_EX200 512, G_EX200_R 784, 785), and prints which calls the others still need;
  - logs `gummi_script_start`, `gummi_weapon`, `gummi_enemy_fire`, `gummi_enemy_leave`, `gummi_script_fault`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`g14`) | PASS for the slice. 135 enemies ran their scripts (134 of object 512, 1 of 784) with no fault: OBJ_INIT started motion 44 and made a kind-33 weapon for each, and their main loops made 140 fire requests (the first at tick 270, from an enemy spawned at 100). The flight reached the goal. |
| The other programs (`g14b.err`) | NOT RUN: they need 61 more calls (table 0's vector, random and other calls; table 3's 1, 2, 6, 11, 18 …), listed by the run. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] Paths (obj+0x460, from the spawn group, FUN_140215770) are not read, so 3:5 answers none, and no G_EX200 follows its path or leaves.
- [U] A fire request makes no missile: the weapon's missile record (FUN_1401f0340) and the enemy shots are not built.
- [U] The motion ids are kept, but the enemies are not drawn and their motions do not play.
- [I] The scripts run in the flight's tick after the stage script (when the gummi object update runs them is not traced). Frame time is 1.

## Verdict

PASS for the slice: one gummi enemy's own script runs on the existing interpreter, from its spawn block.

## Next

#142:
- the spawn groups' paths (3:4/3:5/3:9);
- the enemy shots (missile records, 3:8's effect);
- the remaining calls, by how many programs need them;
- drawing the enemies with their motions.

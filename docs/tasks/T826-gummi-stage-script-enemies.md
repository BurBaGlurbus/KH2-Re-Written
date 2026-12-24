# T826 — Gummi flight: the stage script's zones and waves, enemies with HP, shot hits (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T826 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 11) |
| **Prerequisites** | T438 (the flight part, the rail), T541 (the ship and its gun) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125f` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- the script parser FUN_1401efb50 and the enemyparam loader FUN_1401f27b0 (`r11a`);
- the script object at DAT_140aea270 (`r11b`, refs `r11c`, `r11d`);
- the generators' and zones' updates FUN_1401eecf0 and FUN_1401ef070 (`r11e`);
- zone start FUN_1401ec470, sub-generator FUN_1401ec330 and one enemy's spawn FUN_1401ef230 (`r11f`);
- the script's tick FUN_1401ee780, the enemy factory FUN_1401e2250 and the formations FUN_1401ea880 (`r11h`);
- the enemy class FUN_140212f80 (`r11i`);
- the HP uses (`r11j.txt`) and the damage FUN_140214190 / FUN_1402142d0 (`r11k`);
- the spec `research\issues-20261102\gummi142\gummi-spec.md`.

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g11.out`.

## What the original does

- **The script object.** It sits at DAT_140aea270: table 0 holds the zones (20 bytes each), table 1 the spawn groups (0xb8 bytes each).
- **Zones** (FUN_1401ee780). Each frame, every zone whose distance (+4) the stage's distance (stage +0x18) has reached starts, in table order. A zone with +0xe set is left to another zone's end.
- **Generators** (FUN_1401ec470).
  - A started zone makes a generator of every spawn group whose zone id (+2) is the zone's (+2) and whose difficulty range (+0x23..+0x24) holds the game's (FUN_140151ae0).
  - A generator waits its delay (+4 frames) unless held (+0x25), then runs waves (FUN_1401eecf0). It spawns one enemy every +0x28 frames, waits +0x21 frames between waves and runs +0x22 waves.
  - Each wave walks the three slots in turn (+0x40 + 0x28 k: object id; count at +4).
- **Placement** (FUN_1401ef230). An enemy stands at the group's place (+8) plus the formation offset (FUN_1401ea880: kind +0x27, spacing 100), or on the rail's frame when +0x20 is set (FUN_1401eae80).
- **Enemy records** (FUN_140212f80). The enemy takes its `enemyparam.bin` record by object id (FUN_1401f2720). Its HP (obj+0x450) is the record's +0x20 and its scale is +0x10.
- **Damage** (FUN_140214190). A hit flashes the enemy for 8 frames and takes the missile's attack times the ship's factor. 0 HP never takes damage; HP below 1 becomes -1, destroyed.

## Changes

- `data::gummi_stage`: `Stage::zones`, `Stage::spawn_groups`; `data::gummi_table::read_enemyparam`.
- `gummi::enemy`: the script at run time (zones, generators and their waves, the formations, enemies with HP, `Script::shot`) and the destroyed count.
- `gummi_flight`:
  - runs the script at the rail frame's distance each tick;
  - tests the shots against the enemies, and a shot that strikes one is spent;
  - logs `gummi_zone`, `gummi_spawn` and `gummi_hit`;
  - hands the destroyed count to the world map's result.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p data -p main --all-targets --locked`, `cargo build --release -p main` | PASS |
| Route 1 Level 1 autoplay flight (`KH2RW.exe gummi ... --route 1 --level 1 --autoplay`) | PASS for the script. 63 zones and 262 groups (13 on the rail) were read, with 118 enemy records. 53 zones started and 635 enemies spawned with their HP (60, 80, 300, 800 … and 1 for the small ones). Three shots struck: object 529 was destroyed at tick 327, and object 512 went 80 → 45 at 6766 and 8249. The run reached the goal. |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] Enemies don't move: their paths (table 2, gb::PATH) and their classes' own updates are not built. Most of them stand far from the ship's line (median about 10,000 units), so few shots reach them.
- [I] A shot reaches an enemy within 100 × its scale. The exe tests the enemy's collision shapes (FUN_1401e5b60), which are not read.
- [I] The game's difficulty is taken as 1 (Standard). The rail placement (FUN_1401eae80) is read as the current rail frame.
- [U] Chained zones (+0xe) and the zones' ends (FUN_1401ef070) are not modelled. Nor are formations 4, 5 and 8, or the sub-generator count (+0x26).
- The enemies are not drawn.

## Verdict

PASS for the slice: enemies come from the stage's script with their HP, and the ship's shots damage and destroy them.

## Next

#142: the enemies' movement (paths, their classes' updates) and hit shapes, drawing them, lock-on, the HUD.

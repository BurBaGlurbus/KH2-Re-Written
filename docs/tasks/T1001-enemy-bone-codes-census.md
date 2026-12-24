# T1001 — Enemy bone codes 0x4001-0x4009: census and the weapon anchor

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1001 |
| **Gate** | G-COMBAT, no gate advanced |
| **Owner** | Claude (enemies thread, 2026-11-26) |
| **Prerequisites** | T598, T645 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/enemies-1000` |

## Question

`enemy_combat.rs` left out every collision shape on FUN_1403b50f0's codes other than 0x4000 ("[U] other attachments 0x4001.. are left out", for reaction shapes and camera spheres). Did any enemy lose a shape that way, and where do the codes put an enemy's effects?

## What the original does

Read with plain Ghidra 12.1.4 (headless, read-only project): FUN_1403b50f0, FUN_1403b5450, FUN_1403b5d40, FUN_1403d7600, FUN_1401a7af0, FUN_1403c9b80, FUN_1403c9c00, FUN_1403ba550.

- A code with bit 14 clear is a skeleton bone (bit 15: through the object's bone alias table).
- 0x4000 the object's frame; 0x4001 / 0x4009 the centre of its first kind-1 / kind-9 shape whose group is on (as T598 / T645 have it); 0x4002 the object's model matrix.
- 0x4003-0x4008 go through FUN_1403b5450 with slot `(code - 1) & 1`:
  - an object of class bit 2 (+0x6c8) takes its weapon object in that slot (+0xd60, FUN_1403d7600 → FUN_1403b5d40);
  - any other object takes itself;
  - either way the first kind-15 shape whose group is on gives the bone, and its x offset the reach. 0x4003 / 0x4004 sit at the reach along the bone's x, 0x4005 / 0x4006 on the bone, 0x4007 / 0x4008 at half the reach (DAT_140623a4c = 0.5). There is no check for a missing kind-15 shape.

## Census

A new research example, `collision_bone_census` (`cargo run -p data --release --example collision_bone_census --locked -- <Steam-root> <manifest> [<code>]`), reads every object entry's collision table and effect PAX:

- Collision tables: 13908 entries in 1260 tables. Only 0x4000 appears (1191 entries); no table uses 0x4001-0x4009 or an alias bone. So nothing was left out, and the notes are corrected.
- Kind-15 shapes: only weapon models (object type 5, 189 models) carry them.
- Effect elements bound to the weapon codes 0x4003-0x4008 among enemies: bosses B_BB100, B_EX170 (all four), B_TR000; ordinary enemies M_BB010_AX, M_BB010_SWORD, M_EX620, M_EX620_AL, F_BB050, F_BB060. Since no enemy model has a kind-15 shape, these must hold weapon objects (class bit 2).

## Changes

- `enemy_combat.rs`: the two "left out" notes now give the census result.
- `source/data/examples/collision_bone_census.rs` (new research example).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main -p data --all-targets --locked -- -D warnings` | PASS |
| Census run over the installed source | PASS (output kept outside the checkout: `%USERPROFILE%\kh2-issues-out\enemies-1000\bone-census.txt`) |

Private evidence: decompiles in `%LOCALAPPDATA%\KH2FinalRewrite\research\enemies-1000\bp\`, notes in `t1001-notes.md` there.

## Uncertainty

- [I] Class bit 2 is taken as "holds weapon objects" from FUN_1403b5450's branch; its setter is not traced.

## Verdict

PASS for the finding: no collision shape was missing.

## Next

Enemies do not hold weapon objects in the rewrite (`Sysobj::weapons` is filled only for Sora's side), so the ten enemy types above draw their weapon-code effects at the body centre (`spell_fx::Frames::bone`). Where an enemy's weapon objects come from is still open:
- not its object entry: a second research example, `objentry_row`, shows the four spawn-object words (+0x58..+0x5f) and the weapon joint (+7) are zero for all ten;
- not a script call: their listings have no weapon trap (M_BB010_AX's own effect starts name elements 1, 2, 7 and 13, not its weapon-code element 15);
- left: the class constructors (which set class bit 2), and the motion triggers that start elements on the object (an element on a weapon code started on an object with neither weapons nor a kind-15 shape would read a null shape).

Settle that first, then place those effects on the blade.

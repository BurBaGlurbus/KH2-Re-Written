# T860 — Gummi flight: the ship's knock-back moves it; kills are rewarded as FUN_140214350 does; the ship's hit sound searched (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T860 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 29) |
| **Prerequisites** | T857, T858 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125y` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r29a`–`r29g` (the hit sound search);
- `r29h` (FUN_1401fd1e0), `r29i` (FUN_1401ffe80, FUN_140200650);
- `r29j`, `r29k`, `r29l.txt` (FUN_140214350, the gummi object vtable at 0x142b9d560).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g38.*`, `g39.*`, `g40.*`.

## What the original does

**The knock-back** (3:106, FUN_1401fd7e0):
- The way is turned into the rail's frame (FUN_1401e9f80), its depth dropped and normalised into +0x458.
- +0x5e0 is set to the playerparam's +0x1c, and +0x5e4 / +0x5e8 to its +0x20.
- Flag 0x400 is set, the tumble (FUN_140200440) starts, and the invincibility (+0x5dc = +0x6c) starts unless it is running.
- FUN_1401ffe80 moves the ship each tick by +0x464 × +0x458. +0x464 is +0x5e8 / +0x5e4 × +0x5e0, so the knock-back falls off as its ticks run out, in the same fields the dodge uses.
- The ship's state does not change. FUN_1401fd1e0's case 5 is a different state.

**A kill** (FUN_140214350(obj, killed), the gummi object's vt+0x10):
- It sets obj+0x470 bit 0 and returns early if bit 9 is set.
- It starts the destroy effect (FUN_14020a820, the kind from the record's +7).
- When killed, unless bit 11 is set:
  - the reward: the result's destroyed count +1 (FUN_140209920) and the ship's share (FUN_1401ff7f0, +0x1308 += the record's +0xf);
  - then the prizes (FUN_140214570), or the prize table when obj+0x21c is set.

So the engine rewards every kill itself. Of the flying types, only object 524's script calls 3:114 / 3:135 too (trigger 1; the flight now prints each script's triggers that reach them).

**The ship's hit sound** was not found:
- the ship's hit (FUN_1401ff340) calls no sound site;
- its presentations FUN_1402317f0 / FUN_140231910 are the camera shake FUN_1402c7b70;
- the shot's hit (FUN_14021ee20) only fills hit records (FUN_1403c9b60, FUN_140217590, FUN_14022b690);
- FUN_1401f56d0's three sounds belong to a 256-entry pool with three counted kinds.

## Changes

- `gummi::ship::Ship::knock`: FUN_1401fd7e0's push and invincibility, in the dodge's fields.
- `gummi::script` 3:106: the way turned into the rail's frame.
- `gummi_flight`:
  - the knock-back moves the ship (`gummi_ship_knock` logs whether it knocked);
  - each kill is rewarded as FUN_140214350 does (bits 9 and 11 clear): the destroyed count, and its prize record logged (`gummi_enemy_prizes`, `on: destroy`);
  - 3:114 adds to the same count;
  - the result hands on that count (`destroyed_count`) instead of every kill the shots made;
  - the console lists each script's triggers that call 3:114 / 3:135.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 autoplay flight (`g40`) | PASS: 27 kills, 24 rewarded (the other 3 had bit 9 or 11 set by their scripts). Prize records: 22 × (kind 0 ×2), 2 × (kind 0 ×1). No 3:106 in this stage |
| A knock-back in a run | NOT RUN (no running script reached 3:106) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] The tumble (FUN_140200440) is not drawn.
- [U] The ship's share (+0x1308) and the destroy effect (FUN_14020a820) are not built.
- [U] The prizes are logged, not made.
- [U] The ship's hit sound is still not found.

## Verdict

PASS for the knock-back's movement and the kill reward. The hit sound and the prize pickups remain.

## Next

#142:
- the prize objects (FUN_14020d560's pool) and their pickup;
- the tumble;
- the ship's hit sound, in the HP's presentation code.

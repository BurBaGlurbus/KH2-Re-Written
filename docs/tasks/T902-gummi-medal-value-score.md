# T902 — Gummi flight: the medal value and the score, into the result (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T902 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (Gummi thread, 2026-11-26) |
| **Prerequisites** | T901 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/gummi-900` |

Private evidence, in `%LOCALAPPDATA%\KH2FinalRewrite\research\gummi-20261126\out\`:
- `hud\` holds the medal state, its getters, the medal HUD and the score HUD:
  - medal state: FUN_140207c30, FUN_140207db0, FUN_140207d70;
  - getters: FUN_140207c00 / c10 / c20 / da0 / ad0 / ae0;
  - medal HUD: FUN_140233eb0 / FUN_1402341c0;
  - score HUD: FUN_140234e50 / FUN_140235030.
- `g902g.txt`: the writers of the medal globals.
- `score\` holds the score functions:
  - the adder FUN_140207a50, the stop FUN_140207ac0 and the ship-hit digit FUN_140207a90;
  - the sources FUN_140233920 / 980 / 9b0 / a10;
  - their callers FUN_140214350 and FUN_140214190.
- `g903b.txt`, `g903d.txt`, `g903f.txt`: references.
- `g903g.txt`: the factor table DAT_1405b6160.
- `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r31b\14020e260_FUN_14020e260.c`: the medal pick-up.
- `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-20261102\gummi142\res\1402098e0_FUN_1402098e0.c`: the result fill.

Run: `%USERPROFILE%\kh2-issues-out\gummi-20261126\g902*` (medals), `g903*` (score and medals).

## What the original does

- **The medal value** (DAT_14072b2c0 tens, b2c4 value, b2c8 best, b2cc flags). FUN_140207c30 runs on every medal picked up (FUN_14020e260 case 4):
  - unless the value is at its top (flag 1), the first medal of a run gives value 1;
  - every tenth medal raises the value. This sets flag 2, clears flag 4, and plays a sound: 0xf36b2 for the rises to 5 / 10 / 15 / 20 / 25, 0xf36b3..b7 for the rises to 26..30, and 0xf36b1 otherwise;
  - past 29 the value is held at 30 and flag 1 is set;
  - the best value follows the value.
- **A hit on the ship** sets flag 1 (FUN_1401ff340). The ship's next update (FUN_1401fd1e0 at 0x1401fd416, or FUN_1401fdf90) does three things:
  - FUN_140207db0 takes 1 off the value. At the top it takes 5 / 10 / 15 off instead, by the mission's level. It clears the tens, keeps the value at 0 or more, and sets flags `& ~3 | 4`;
  - FUN_140207a90 adds 1 to the score's last digit unless it is 9;
  - the ship's effect 1 starts (FUN_1402c6e00(container, 1, …)). This is the ship's hit effect, which earlier records said was not found. It is not built here (no ship model).
- **The result** (FUN_1402098e0):
  - +0 is the score (DAT_14072b130);
  - +0x1a is the **best medal value** (FUN_140207c10 → DAT_14072b2c8), not the count of medals. The count is +0x12 (FUN_140209940);
  - rank.bin kind 0 ranks on the value (DAT_14072b2c4).
- **The score** is added through FUN_140207a50. Nothing is added once DAT_14072b134 is set (FUN_140207ac0, at the ship's goal). Above 99,999,990 the score is held there plus its last digit. The sources:
  - an enemy destroyed with its reward (FUN_140214350, also FUN_1402144f0) calls FUN_140233920: the enemyparam record's +8 times the factor of the medal value (DAT_1405b6160: 1.0, 1.0, 1.2 … 6.0, 6.5, 7.0, 8.0, 10.0), rounded to tens (5 up);
  - a medal (FUN_1402339b0, after the value's rise) scores factor · 100, rounded to tens;
  - a hit on an enemy that leaves it standing (FUN_140214190 → FUN_140233a10) scores 10, or 100 at value 30;
  - FUN_140233980 (+100, or 1000 at value 30) comes from FUN_140231350 and FUN_14022b770. Its source was not identified.

## Changes

- New `gummi::medal::Medals`: `collect` returns the rise sound; `hit(level)`.
- New `gummi::score::Score`: `add`, `destroyed`, `medal`, `enemy_hit`, `ship_hit`, and `stopped`.
- The flight wires these in:
  - a medal raises the value (and its sound), then scores;
  - each ship hit lowers the value and adds the score digit;
  - kills with their reward (and the scripts' 3:114 rewards) score their record's +8;
  - non-lethal hits score 10;
  - the ship's goal stops the score.
- The numbers handed to the world map's result now carry the score and the best medal value, where they had 0 and the medal count.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p effect -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| Route 1-1 (`g902`): medal value | PASS: 21 medals took the value to 2; every ship hit that run came with value 0 |
| Route 1-1 (`g903`): score | PASS: hits on object 512 scored 10 each and its kill 200 (its record's +8 at factor 1.0). The score was 7906 at the goal and 8036 when the ship took its goal state (tick 8878); it stayed 8036 to the result. The last digit, 6, is the run's 6 ship hits |
| Result panel showing the new numbers after a played flight | NOT RUN (autoplay does not hand back to the world map) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The value's loss is applied on the tick of the hit. The exe applies it in the ship's next update, one tick later.
- [I] Non-lethal hits always score 10 here. FUN_140214190 also scores on its early returns (flag 3 / an HP of 0). The rewrite's enemy hit does not tell those cases apart.
- [U] FUN_140233980's source is not identified, so those points are never added.
- [U] The +6 / +7 / +0x1b result bytes (destroyed count, level, rank) are unchanged by this record.

## Verdict

PASS for the slice.

## Next

#142: the flight HUD. MENU_MEDAL draws the value, tens and destroyed count. MENU_SCORE draws the score. MENU_GAUGE draws the HP.

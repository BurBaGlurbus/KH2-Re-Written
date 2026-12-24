# T1349: Summons gain EXP and level up (#211)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #211; summons (T206, T722). |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | the summon drain (`Gauge::drain_frame`), the Status screen's Summon row (`status_forms`). |
| **Build/source identity** | local main after ff99a53c; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- FUN_1403c0b50 (form or summon time) counts the whole bars before and after the change. When the gauge's mode
  (stat+0x1af) is 3, the summon's, it hands the bars used up to FUN_14040d530.
- FUN_14040d530(bars), for bars above 0 and with the area's no-EXP flag (FUN_1403a3c40) clear:
  - The summon EXP (DAT_1409acf94, save +0x36e4) gains the bars.
  - FUN_1403e89b0 returns the fmlv row for the summon level (DAT_1409acdd6, save +0x3526): a bsearch on id = level.
    It returns none once the level reaches FUN_14040d680's cap.
  - While a row is there and the EXP reaches its +4, the level goes up and the EXP loses the row's need. A panel is
    made: FUN_1403ed480(0xc5bd); the row's +2 ability goes to Sora (FUN_1403c3f00(ability, 1)) and to the panel's
    second line; FUN_1403edc00 hands Sora's name (0x1405c8f60[1]), the first line and the level to FUN_14017deb0's
    queue; FUN_1403c2100 and FUN_1403e66c0 refresh the status and the progress.
  - With no row left, the EXP is set to 0.
  - After any level, FUN_1403ed390 plays system effect 0x10 on Sora.

## What changed

- `player::drive::Gauge::summon_bars`: `add_time` collects the bars used up in mode 3.
- `player::forms::summon_exp`: FUN_14040d530's loop, on the fmlv form-0 rows and the cap.
- `test_room::summon::gain_exp`, after the summon's drain each frame:
  - It reads and writes the save's level and EXP. A level of 0 is read as 1, as the Status row reads it.
  - It gives each level's ability to Sora's first empty slot and rebuilds his abilities, as the forms' EXP does.
  - It queues the panels and plays effect 16.
- `visual::level_up::Kind::Summon`: Sora's form-panel group, with the level shown. 0xc5bd is loaded with the
  level-up texts.
- `status_forms`: the cap and the save offsets are shared with the summon.

## Runs

- sx1/sx2: `--summon-tour`, `party-hb04-n.json`, 3000 frames, release build. Two summons ran, each dismissed after
  using one bar. sx2 logged `summon_exp` with EXP 1 and then 2 at level 1. In sx1 the save's level 0 kept EXP at 0,
  which led to the level-1 floor. No level was reached in the run.

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- `cargo clippy -p player -p visual -p main --lib --no-deps --locked`: no findings in the changed code.
- rustfmt on the changed files: PASS.
- A level-up in a run: NOT RUN. The tour's summons use one bar each.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] FUN_14017deb0's queue (at +0x3940 of the panel block) is drawn here as Sora's form panel with its level. Its
  own sprite group is not traced.
- [I] The area's no-EXP flag (FUN_1403a3c40) is not read, as for the forms' EXP.
- [I] The cap comes from the summon items in the room's stock. A room without them caps the level at 2.

## Verdict

PASS at build and run level for the EXP; the level-up NOT RUN.

## Next

A summon long enough to reach level 2, and a look at its panel beside the installed game.

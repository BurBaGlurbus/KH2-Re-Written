# T827 — Game Settings: Display Resolution (#188)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T827 |
| **Gate** | G-SETTINGS, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 11); burba asked for the row (2026-11-25) |
| **Prerequisites** | T521 (the Game Settings overlay), T804 (held keys, the Voices row) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125f` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- CResolution's constructors, its destructor and its update FUN_140518290 (`r11n`, `r11o`; vtable 0x1405ff198 from `research\issues-20261102\g\vft.txt`);
- the list and pick FUN_140517ee0 and the apply FUN_1405086a0 (`r11q`), with the list's references in `r11p.txt`;
- the constants (`r11r.txt`);
- the mode enumeration FUN_14011c970 and the screen-mode hand-off FUN_1405084d0 / FUN_140508430 (`r11s`, `r11u`);
- the row helpers FUN_1405177c0 / FUN_140517a60 / FUN_140517cf0 (`r11w`) and the anchors (`r11v.txt`).

## What the original does

- **The list** (CResolution, FUN_140517ee0 -> FUN_14011c970).
  - The monitor's modes from EnumDisplaySettingsA, at least 800 x 600 each, and only 16:9 ones in screen mode 2 (Windowed). Sorted, each size once, and stored largest first (DAT_142b558d0, 8 bytes a size).
  - With no mode, a fixed list: 1280 x 720, 1600 x 900, 1600 x 1200 (not windowed), 1920 x 1080, 2560 x 1080 (not windowed), 2560 x 1440, 3840 x 2160.
- **The pick.** The size nearest the current one (or the window's size in screen mode 1), else 1920 x 1080, else the first.
- **The row and its panel.** The page row is 0x330002 "Display Resolution" (help 0x330102). Its panel is layout 250, with eight layout-850 rows at nodes 0x105..0x10c (DAT_140783288) that scroll. Each shows "%d x %d" (FUN_1405177c0), anim 4 on the cursor and the check on the stored size; the panel's help is 0x330e02.
- **Applying.** Choosing another size applies it at once (FUN_1405086a0: DAT_142b558c4/c8) and stores it in the config record (+6/+8). It then asks CResolutionConfirmMenu's question (state 3); No or the time running out puts the old size back (state 5).

## Changes

- `visual::settings`:
  - `Settings::resolution` (saved in the rewrite's own settings file; config1525.dat is not touched);
  - the list (`resolution_list`, the monitor's modes handed over by `set_monitor_modes`, or the fixed list) and the pick (`nearest_resolution`).
  - The camp's Window Size hands the size back to itself.
- `game_settings`:
  - the Display page has the exe's six rows, with Display Resolution second;
  - `choices::Choice::Resolution`: the eight scrolling rows and the countdown question, with the old size put back on No.
  - The `game_settings_choice` and `screen_mode_answer` log lines carry the size.
- `settings_room::apply_settings` reads the primary monitor's video modes. It sizes the window to the Display Resolution in Window mode, and in Fullscreen picks the monitor's mode of that size with the highest refresh.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p visual -p main --all-targets --locked`, `cargo build --release -p main` | PASS |
| `--party-camp-tour` with `KH2RW_TOUR_KEYS=40:2,600:8`, `KH2RW_GAME_SETTINGS=100:open,130:decide,160:down,190:decide,220:down,250:decide,300:left,320:decide` and a throwaway `KH2RW_SETTINGS_FILE` | PASS. The Display page shows Display Resolution second, and its panel lists this monitor's 16:9 sizes (2560 x 1440, 1920 x 1080, 1600 x 900, 1280 x 720). Choosing 2560 x 1440 asked the countdown question (`gs-res\test-room-01.png`), Yes kept it (`screen_mode_answer` yes, 2560 x 1440), and the throwaway settings file saved it. |
| No and the countdown running out | NOT RUN (the same code path as Screen Mode's) |
| A monitor with more than eight sizes (the scrolling) | NOT RUN |

## Uncertainty

- [I] Borderless takes no size: the window covers the monitor, as the help text says.
- [I] The pick has no distance limit (the exe's starting distance, DAT_1405a9cd0, was not read).
- [U] The exe's scroll bar (nodes 0x10d / 0x10e, FUN_140517cf0) is not drawn.

## Verdict

PASS.

## Next

#188: Button Calibration, and Frame Rate together with V-Sync.

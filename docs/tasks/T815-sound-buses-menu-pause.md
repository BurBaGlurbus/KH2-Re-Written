# T815 — Sound buses: bus 1 takes the music volume, and a menu pauses the field's buses (#182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T815 |
| **Gate** | G-AUDIO, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 6) |
| **Prerequisites** | T804 (the bus per sound, the voices gain) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t188\t188-spec.md`; `research\issues-pass-20261125\t174\out\pbd` (FUN_140138e80), `pb3`, `pb5` (FUN_1401df710, FUN_1401dcbf0, FUN_1401dcbc0, FUN_1401dc190, FUN_1402eb810, FUN_1402eb790), `pb*.txt` (their callers), `dd.txt` (DAT_140623a4c = 0.5).

## What the original does

- The Sound rows set bus 1 (BGM), buses 2, 4, 5, 6, 7, 8 (Sound Effects) and bus 3 (Voices); each sound's bus is its SCD header's.
- A menu opening calls FUN_1402eb810(-1): mode 1 when an event is current (FUN_1403ac220), else 2, pushed on a small stack (FUN_1401dcbf0, DAT_140ad8030 / DAT_140ad803c) and applied by FUN_140138e80. Closing pops it (FUN_1402eb790 -> FUN_1401dcbc0). FUN_140138e80:
  - modes 1 and 2 pause buses 2, 3, 5, 6, 7 and 8 with a fade of 0x14; mode 0 resumes them with the same fade;
  - the music streams (the list at DAT_140713470, +0x3e == 1): mode 1 pauses them, mode 2 sets their volume to half (DAT_140623a4c = 0.5), mode 0 restores it.
  - Bus 4 (the menus' own sounds) is never touched.

## Changes

- `audio`: `MUSIC_BUS` (a clip on bus 1 takes the music gain as the music keys do), `PAUSED_BUSES`, `Mixer::set_menu_pause(mode)`: the paused buses fade to silence and then stand still, mode 1 also stops the music, mode 2 halves it; mode 0 fades them back.
- `test_room::camp_menu::camp_tick`: while a menu is up (the camp, a world screen, the shop, the Journal, the save files), the pause is mode 1 if an event is current, else 2; it is logged as `menu_sound_pause`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p audio -p main --locked` | PASS |
| The job board opened over tt06's field and cancelled (`--party-camp-tour`, `KH2RW_TOUR_WORLD_MENU=60:62`, keys `80:4,100:8,140:8`) | PASS: `menu_sound_pause` mode 2 as the board opens at 60, mode 0 the tick after it closes at 131 |
| Listening check against the installed game | NOT RUN |

## Uncertainty

- [I] The fade's 0x14 is taken as 20 frames at 60 a second.
- [I] The music is taken as the music keys plus bus 1; the exe's stream list may hold other streams.
- [U] Which bus each installed SCD names was not counted.

## Verdict

PASS for the trace and the change at build level.

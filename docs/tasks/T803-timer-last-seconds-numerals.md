# T803 — The mission timer's last seconds: 3, 2, 1 with their sound (#174, #175)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T803 |
| **Gate** | G-HUD (mission widgets), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25) |
| **Prerequisites** | T554 (the timer and `visual::mission_timer`, which already named the numerals' groups and sound), T800 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): FUN_14018d830 in `%LOCALAPPDATA%\KH2FinalRewrite\research\decomp-guided-20261114\t701\d\vt\`; FUN_1401570d0 in `research\issues-pass-20261125\t174\out\d70`. Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\struggle*`.

## What the original does

FUN_14018d830 (the clock readout's frame), for the clock (+0x1ea0 = -1) while it counts down (FUN_1401570d0: DAT_140abb868 == 1) with no hours and no minutes left, makes at most one numeral a frame (chained tests), each once a show (+0x1e90 bits 0..3, cleared by FUN_14018d1b0) and only while its sprite is not alive:

- 2 whole seconds left: group 0x1f ("3") and se000 0x2b (FUN_1401dd170);
- 1 left: 0x1e ("2") and 0x2b; 0 left: 0x1d ("1") and 0x2b;
- the end (0 frames): 0x1c, silent.

The numerals hang from the readout's root (+0x60), not its frame, so their groups place themselves. `visual::mission_timer` had the groups, the sound and the second-to-numeral rule, but nothing drew or played them.

## Changes

- `test_room::mission_readout::Readout::last_seconds`: the rule above, with the bits and the playing numerals kept on the readout; the sound goes to the room's sound queue (`timer_numeral`). The numerals are drawn with the readout's quads and dropped when their group has played out (`visual::mission_timer::group_done`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p visual -p enemy --locked` | PASS |
| Hayner rematch (`struggle-tt04-hayner.json`, `--autoplay`, left to time out) | PARTIAL: "3" on screen at tick 3490 (capture) and se000 0x2b played at ticks 3448 and 3483; the autoplay opened the camp before the last second, so "1" and "0" were not seen |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The numerals' age steps with the HUD's frames, as the readout's other sprites do.
- [U] The numerals' place on screen was not compared with the installed game.

## Verdict

PARTIAL: traced and built; seen in a run up to "2"; installed-game comparison NOT RUN.

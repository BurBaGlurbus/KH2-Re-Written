# T553 — Mission counts and the combo counter on screen

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("keep working", issues #174 and #175). Gate: development of the field HUD in the test room; no final gate is inferred.
Prerequisites: T550 (counts and combo), T552 (Struggle orbs), the limit HUD's dk::COUNTER (`visual::limit_hud`). Build identity: branch `issues-struggle-orbs` from local `main` at `7fc843d6` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum-rounds-20261110\d\r28` (FUN_1403f9da0, FUN_1403f9e40), `d\r29` (FUN_14017b500, FUN_14018be20). Runs: `%USERPROFILE%\kh2-issues-out\struggle\h5\` (Hayner rematch), `cups\c5\`, `cups\c6.jsonl` (P&P Cup round 1, `.local\test-room\cup-he09-r1e.json`, `--enemy-combat-tour`); captures kept in `%USERPROFILE%\kh2-issues-out\hud\`.

## What the executable does

- As the mission starts (FUN_1403fc080), each widget record's show runs. A count's (YS::MISSION_COUNT vt+0x10, FUN_1403f9da0) makes a dk::COUNTER (FUN_14017b500 → FUN_14018be20) from the record's layout in the mission BAR, on its side and slot, with the digits of its maximum (FUN_1403b6f90) and mode = the maximum's bit 30; it points at the count's value (+0x38) and maximum (+0x24).
- Mode 0 is the frame (group 3), the label (9) and one row of digits (0xc); mode 1 adds the separator (0x17) and a second row (0x18). The combo counter (FUN_1403fa730) is mode 1: its hits and its best.

## Changes

- `visual::limit_hud::ComboCounter::with_mode`, `set_value`, `set_second`: mode 0 draws one row and needs only its groups.
- `test_room::boss`: the widgets of the kind-5 and kind-7 records (`CountWidget`).
- `test_room`: `Hud::mission_counts` made at the mission's start, following the counts and the combo, released with the mission, a disabled count taken down; drawn after the gauges.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| Hayner rematch (`struggle-orbs-hud.png`): the two ORBS counters, Sora's 130 at the left and Hayner's 070 at the right, follow the counts | PASS |
| P&P Cup round 1 (`coliseum-score-hud.png`): SCORE at the left, HIT COMBO / MAX COMBO at the right | PASS |
| `c6.jsonl`: kills by the tour score 2, 3 and 13 points; combo and best follow; the world work's score and kills rise | PASS |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- The counters stack in the HUD slot table at the record's slot; its order against the other HUD popups follows the limit HUD's stacking and is not compared.
- [Not built] The count's warning sound and blink (vt+0x20 / +0x28), the timer widget (kind 4, `ti_t`), the Struggle orbs' own sprites.

## Verdict

PARTIAL: counts and the combo show from the game's own layouts; the timer and the warning look are open.

## Next

The mission timer widget (kind 4, YS::MISSION_TIMER) and the count warning.

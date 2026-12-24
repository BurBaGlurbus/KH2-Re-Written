# T556 — A mission's start banner and a cup's round number

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project thread ("keep working through issues", #175). Gate: development of the field HUD in the test room; no final gate is inferred.
Prerequisites: T550 (place record), T553 / T554 (mission widgets). Build identity: branch `issues-timer` from local `main` at `25995342` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\coliseum175-20261107\d\c1` (FUN_1402db9f0), `d\c2` (FUN_1402db350, FUN_1402db620, FUN_1402db6b0); `coliseum-rounds-20261110\d\r1` (FUN_1403fb000, FUN_1403ad2d0), `d\r34` (FUN_1403a3fd0); the digit table at 0x140741cf0 read from the installed executable. Run: `%USERPROFILE%\kh2-issues-out\cups\b1\` (P&P Cup round 3, `.local\test-room\cup-he09-r3e.json`, `--enemy-combat-tour`); capture kept as `%USERPROFILE%\kh2-issues-out\hud\coliseum-match3-banner.png`.

## What the executable does

- The mission record's kind-1 sub-record names the start overlay (+4) and its own layout (+5, FUN_1403faf60 → FUN_1403f9d00).
- FUN_1403a3fd0 loads the mission and starts that overlay (FUN_1403fb000 → FUN_1403ad2d0), handing its banner mode and round to the event (FUN_1402cc4b0 → DAT_1407406f0 / DAT_1407406f4). For a mission of kind 0x1e, the cup's last round (10, or 50 for battle program 0xc4) gets mode 3, the round before it mode 4, and any other round mode 2 with its number. The other missions keep mode 1 with no number.
- The overlay's op 0x50 (FUN_1402db9f0) makes `sa::COUNTDOWN`, playing group `mode` of the overlay's layout. With a number it also makes `sa::ROUND_NUMBER`: three digit sprites (digit d is group 7 + d, the table at 0x140741cf0), with leading zeros hidden (group 0x11). The digits are laid right to left from the banner's place plus half their total width.

## Changes

- `visual::mission_banner`: `digit_groups` and `quads` (banner and digits by age).
- `test_room::boss`: the start record's layout, the banner's mode and round from the place, `Overlay::countdown` (op 0x50's frame), `Mission::banner_quads`.
- `test_room`: `Hud::mission_banner` drawn with the mission widgets.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (1 new test) | PASS |
| P&P Cup round 3 (`b1`): "READY? MATCH 3" over the arena from the overlay's layout, the 3 coming in after the banner | PASS |
| Rounds 9 and 10 (modes 4 and 3); a mission other than a cup's | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The digits' place is the banner group's child position; FUN_140192be0 / FUN_140192e40 / FUN_140192e60 are not traced. In the capture the number sits just right of "MATCH" and a little low.
- [I] The banner is drawn while the start overlay runs. The executable's `sa::COUNTDOWN` lives until its own sequence ends (FUN_140193060).
- [U] What FUN_1402c87f0 / FUN_1402cfba0 skip (op 0x50 is passed over when either is true).

## Verdict

PARTIAL: a cup round's banner and number show from the game's own art; the last two rounds' banners and other missions' banners are unchecked.

## Next

Rounds 9 and 10 of a cup; the timer's warning.

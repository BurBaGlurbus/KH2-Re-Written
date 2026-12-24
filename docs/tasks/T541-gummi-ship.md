# T541 — The Gummi Ship flies and fires

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08..09, requested by burba through the project thread (GitHub issue #142). Gate: development of the Gummi flight; no final gate is inferred.
Prerequisites: T438 (rail, camera, stage map). Build identity: branch `gummi-lightcycle` from local `main` at `9a8e6333` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\gummi-flight-20261108\ship-spec.md` (Ghidra runs `out\r1`, `out\r2`; decoders `py\`); run `%USERPROFILE%\kh2-gummi-out\g1` (+ `.out.txt`).

## What the executable does

- The flight reads pad mode 2 (table 0x1405c3710): logical 0x100 (decide) fires, 0x400 (back) dodges.
- The ship (gb::PLAYER, DAT_140af0540) is an offset in the field plane (field +0x80). FUN_1401ffe80: with the stick, speed = min(speed + 2·accel, mag·max speed) and the direction is the stick; without it, speed falls by 2·decel. The offset moves by speed·direction·dt·0.5 plus the dodge's term, clamped to ±180 × ±140 (FUN_1401e9b00). playerparam record 0: max 10, accel 2, decel 2.
- Dodge (FUN_1401fe860): 30 ticks, 20 of invincibility, roll 30°/tick against the direction, the dodge speed fading linearly. Bank (FUN_1401fd930): toward ∓60°·mag, blend 0.3. Roll (FUN_1401fda40): decays ×0.911046 (FUN_1403b4d30(0.85)), roll speed ×0.971534.
- Fire (FUN_1401fd040): a press asks each gun to fire. G_BL500's SEARCH_GUN fires 2 shots 6 ticks apart; missile record 5: speed 120 a tick, life 30, spawned 100 ahead; attack 35.
- The ship's look is the chosen blueprint's blocks (DAT_1409a8880); the exe has no fallback.

## Changes

- `gummi::ship`: playerparam and missileparam readers, `Ship::tick` (move, box, dodge, bank, roll, invincibility, z decay), `Gun` (burst), `Shot`, with unit tests on generated records.
- `visual::controller::MODE_GUMMI`.
- `gummi_flight`: the devices (or the unattended script) through pad mode 2 into the ship, gun and shots each 60 Hz tick; `gummi_ship` log events every 20 ticks.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked --no-fail-fast`, release build with `--features skate3` | PASS |
| Unit tests: acceleration 4/8/10, box, stop in 3 ticks; dodge roll and fade; decay constants; burst 2 shots 6 apart; shot range | PASS |
| Route 1 Level 1 unattended (`g1`) | PASS: playerparam max speed 10 and missile 5 (120, 30) read from the install; the stick takes the ship to x 180, then up-left to (−180, −140); fire presses give 2 shots each; the dodge at 400 gives 19 ticks of invincibility and the roll |
| The ship drawn | NOT BUILT: no block mesh file found (`obj/G_BL500.mdlx` and `gumiblock/*.mdlx` are not in the packages) |
| Against the installed game | NOT RUN |

## Uncertainty

- Shots fly along the rail frame's +Z, the stage's measured travel; the spec's "rail −Z" is read as the exe's matrix order [I].
- Not built: enemies and the stage's script tables, hits on the ship and its HP, the lock-on, field turns, Teeny ships, the HUD, the goal event; score, medals and destroyed count stay 0.

## Verdict

PARTIAL: the ship's movement, dodge, bank, roll and basic gun follow the executable; it is not drawn and there is nothing to shoot yet.

## Next

Locate the block meshes (blueprint data, `gumiblock/tex.bar`), then the stage's spawn tables and enemies (enemyparam.bin, gb::PATH), hits and score.

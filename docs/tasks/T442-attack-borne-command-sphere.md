# T442 — Reaction commands carried by attacks: the sphere as floats, any owner; Xigbar's Warp Snipe

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("start making all
reaction commands on enemies first then bosses 1:1 using ghidra"; "keep going"); follows T441.
Gate: combat and HUD (P19/P20 work); no gameplay gate moves. Prerequisites: T211 (attack-borne
commands), T441. Build: local `main` at `1ca9d63` plus this change, built in a private clone;
package 0.1.2, Rust 1.99.0 Windows MSVC, release for the runs. Source: the selected Steam KH2FM
build 15194255, validated at each run; the install was only read. Plain headless Ghidra; no
Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`out/x24`
decompile of FUN_140437b70, T211's FUN_140407b40, `reach.py`, runs `eh10C`, `eh10D`, `eh10E`,
`eh10F`).

## What the executable does

`attack_set_rc` (2:51) calls FUN_140437b70 with the attack, the receiver, the command and two
floats: +0x118 = the attack's owner, +0x114 = the receiver, +0x11c = the command, +0x120 = the
radius, +0x124 = the height, or the radius when the height is not above 0. FUN_140407b40 offers
every attack whose +0x11c is set, at its position plus offset, building the candidate's reference
with the +0x118 object (FUN_1403bee00); `attack_set_rc_owner` (7:34) changes that object and
nothing else is asked of it.

Xigbar (B_EX140): his `atk_charge_shot` act (slot 204, frame effect 35) reaches trigger 16, which
makes the shot carrying Warp Snipe (492); his trigger 11 handles 492, 597, 491 and 598, and the
597 shot belongs to Sora (`attack_set_rc_owner` with trigger 11's first argument).

## Changes

| Change | Where |
|---|---|
| `attack_set_rc` keeps the radius and height as floats (they were read as integers, so every attack-borne command had a sphere of about 1.1e9 and showed from anywhere) | `game/enemy/src/traps/attack.rs`, `attack.rs`, `test_room/enemy_script.rs` |
| Attack-borne commands are offered whatever their +0x118 owner (the room dropped those owned by another object) | `test_room/reaction_command.rs`, `enemy_script.rs` |
| Tour aid `KH2RW_TOUR_ACTS=<act,...>`: the act sweep starts only these acts [tour setup] | `test_room/enemy_battle_tour.rs` |
| Unit test for the sphere | `traps/attack.rs` |

## Runs

| Run | Result |
|---|---|
| `eh10C` (Xigbar, `atk_charge_shot` every 400 ticks, before the float fix) | Warp Snipe (492) taken 4 times, captures 253 and 254; the probe showed its sphere radius as 1,128,792,064 |
| `eh10F` (after the fix) | the shot's sphere is 200: Warp Snipe shows only while the shot is within reach and was taken once (captures 253, 254); the return shot (597) did not appear: it is made by a bullet thread on a flag the run did not set [U] |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,340 tests |
| `cargo build --locked --release -p main` | PASS |
| `python tools/progress.py` and its tests | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- The trigger for a command whose +0x118 is another object goes to the attack's maker [I]; the
  facing gate turns with the maker [U].
- Every earlier run that offered an attack-borne command (T211, T436–T441) used the oversized
  sphere; their offers came earlier and from farther away than they should.

## Verdict

PARTIAL. Attack-borne commands now have the executable's sphere and owners; Xigbar's Warp Snipe
runs in the room. His return shots (597/598) are open.

# T880 — Light Cycle: where Sora's swings reach, the left swing's stick, and an aimed-swing test aid (#169)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T880 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 35) |
| **Prerequisites** | T540, T834, T836, T838, T840 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126e` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\r35g.txt` (every instruction on +0xb50: FUN_1403b2340 writes it as a pair, FUN_1404034b0 and FUN_140403d70 move by it, FUN_140403550 and FUN_140403be0 test its sign).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\cyc-a` … `cyc-d` (`minigame-tr02.json`, `--autoplay`, `KH2RW_AREA_ENEMIES=1 KH2RW_CYCLE_BRAKE=20000 KH2RW_CYCLE_TURN=left,right`).

## Findings

- **Cross's swing (motion 0xb8, ATKP 1003)** reaches, in Sora's frame, from 277 on his right to 14 on his left and 115 ahead or behind (sphere radius 60 counted in; `cycle_swing_volume`, 1348 frames in `cyc-a`).
- **The riders sit on his left.** Through the race they ride alongside at about 300–550 on his left, where the right swing never reaches. The hits of earlier runs all came from riders that drifted to his right (−96, −139).
- **The left swing.** Cross swings left (0xb5) while the command manager's +0xb50 is below zero. +0xb50 is the stick's x: FUN_1403b2340 writes it with the y as a pair, and the slot-37 move (FUN_1404034b0) scales by it. That settles light_cycle.rs's [I]. So the left swing needs the stick held left as Cross is pressed.

## Changes

- `enemy_battle_hits`: a [Test] `cycle_swing_volume` log of Sora's attack spheres in his own frame while on the cycle.
- `KH2RW_CYCLE_ATTACK=aim` [Test aid; not a rule of the original]: a live rider within reach on either side has the autoplay press Cross with the stick leaned toward it (`tour_input::aim_cycle_swing`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `cyc-b` (right side only) | 2 riders destroyed, count 3, no clear (9400 ticks) |
| `cyc-c` (both sides) | **3 riders destroyed** (756, 1352, 1707), count 2. The lean steered Sora into a wall: crash and game over at 4300, with the last rider alongside at full HP |
| `cyc-d` (one aimed press every 8 ticks) | 0 destroyed; game over at 8344. Dropped |
| The clear | NOT REACHED |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The reach box adds a rider radius of 100 and is not the riders' own body shapes.
- [U] Why the lean drifts into the wall: the stick's x is also the cycle's sideways move. A player would release it between swings.

## Verdict

PARTIAL: the swing's reach and side rule are traced. The aid destroys more riders than before but has not reached the clear.

## Next

#169: lean only for the press tick (hold Cross with the stick leaned for one tick, then centre it), or have burba play the race by hand (the recipe in #169).

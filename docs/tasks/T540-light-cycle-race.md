# T540 — Space Paranoids: the Light Cycle race starts and runs

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08..09, requested by burba through the project thread (GitHub issue #169). Gate: Light Cycle race; no final gate is inferred.
Prerequisites: T463 (the ride), T450 (minigame starter), T318 (mission scripts). Build identity: branch `gummi-lightcycle` from local `main` at `9a8e6333` plus this change, package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\lightcycle-20261108\` (`findings.md`, decompiles `out\lc1`..`lc7`); runs `%USERPROFILE%\kh2-gummi-out\tr1`..`tr3` (+ `.jsonl`), config `.local\test-room\minigame-tr02.json` (tr02, battle program 0x49).

## What the executable does

- tr02's mission scripts (MS102A/B/FREE) do not start the race: MS102A only counts its 5 down on signal 75 (4:20) and, at 0 (signal 14), plays motion 0xa1 on the player and locks the mission.
- The race's start is the mission record's kind-1 sub-record (`0x02360402`): FUN_1403a31a0 case 0 keeps it at mission +0x68 (FUN_1403faf60), and the area's mission load plays it at once (FUN_1403a3fd0 → FUN_1403fb000). Its +4 byte is the event's BAR entry: `re_lightcycle-0a`, 150 frames, a fade, Countdown (0x50) at 61, the start banner (SequenceEffect) at 144.
- Countdown (FUN_1402db9f0) is a round-number presentation (`sa::ROUND_NUMBER` sprites); it changes nothing in the race.
- TRPLAYER's init plays motion 0x2c, which runs 150 frames and holds its last (FrameEnd = FrameReturn = 150): the rider is still while the start event runs, then rides.
- Turn prompts: tr02's spawn groups hold type-7 zone points. FUN_1403fe320 case 6 asks FUN_14040c550 every frame the player is inside: the point's +0x1c word is the sides (bit 0 left, bit 1 right), the zone's activator +0x28 bit 0 only shows the arrows. FUN_14040c640 plays DAT_140608de0's groups and takes L1/L2 or R1/R2 as player obj+0xe18. TRPLAYER slot 4 turns the engine facing by −π/2 for left.
- FUN_1403b9090 keeps the rider inside a turn zone while one is offered (FUN_14040c4b0) [not ported].
- The spawn groups place object 0x5f5 directly; FUN_1403df930 hands type-0 objects to the player factory.
- Enemy riders' scripts (M_EX600_LC_*) enter ACTION_LIGHTCYCLE with 1:268, steer with 1:269 and 1:111; the action pushes forward at PRTY 54's run speed and keeps +0x28 (0.95) of the last forward speed (FUN_1404216e0, FUN_1404215d0).

## Changes

- `game/area`: type-7 points request `CyclePrompt { mask, show }`; object 0x5f5 counts as the player spawn.
- `player::light_cycle`: the prompt task (`Prompt`, FUN_14040c640) and its groups; Left turns +π/2 in the room's yaw (π − engine yaw); `Tuning` keeps PRTY +0x28.
- `visual::cycle_prompt`: the two `tr_cy.2ld` sprites (FUN_140563050).
- `test_room/boss.rs`: `Mission::start_event` from kind 1, played from the mission's load with the rider as its anchor; the Light Cycle missions load the `tr_c` sheet.
- `test_room/light_cycle_race.rs`: the prompt task after the zones, the arrows on the HUD, F_TR140 drawn under the rider (posed from its set's slot 2), PRTY 54 for the enemy riders; `KH2RW_CYCLE_TURN=left|right` [Test] takes each offered turn.
- `enemy`: 1:268 puts a script object in the cycle action (`Sysobj::cycle`, `update_cycle`); `Env::lightcycle_keep`; the room's env gives PRTY 54's run speed and kept share.
- The test room's own Shadow stays out of the Light Cycle missions.

## Checks

| Check | Result |
| --- | --- |
| Unit tests: prompt offer/take/hide, quarter turn sign, enemy rider forward/strafe | PASS |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (also after merging main), `cargo test --locked --no-fail-fast`, `cargo build --locked --release -p main --features skate3` | PASS |
| tr02 unattended (`tr3`, program 0x49, `KH2RW_CYCLE_TURN=left`) | PASS: MS102A starts with its start event's camera; the rider holds 0x2c until tick 300, rides at 50 a tick, the zone shows the arrows at 663 and offers at 713, Left taken at 714 and 1160, no crash to tick 1600; capture at 400 shows the cycle body under the rider |
| Enemy riders in the room | NOT RUN: b_93's group points did not fire on the route the tour rode |
| Against the installed game | NOT RUN |

## Uncertainty

- The start event's camera is anchored on the rider [I: FUN_1403fb000 binds object 0x236].
- The start banner (st_t), the Countdown's sprites and the clear rules (who raises signal 75) are not drawn or traced.
- FUN_1403b9090's zone clamp is not ported. F_TR140 holds one pose; the exe plays the rider's motion numbers on it.
- Enemy riders: no lean motions, no bit-7 wall hits (attacks 0x3e0/0x3e1).

## Verdict

PARTIAL: the race starts from its start event and runs on its own with its turn prompts, arrows and cycle body; enemy riders ride by their scripts but are unchecked in the room; the banner, counter and clear are open.

## Next

Trace who raises signal 75 (the riders' deaths), spawn b_93's riders on the route, draw the start banner.

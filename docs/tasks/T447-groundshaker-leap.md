# T447 — Groundshaker's Leap: a made boss part plays its own motions

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("Groundshaker
Leap"); follows T441 (where Leap was found gated on another object's range) and T446. Gate:
combat and HUD (P19/P20 work); no gameplay gate moves. Prerequisites: T441, T442. Build: local
`main` at `d682ce6` plus this change, built in a private clone; package 0.1.2, Rust 1.99.0
Windows MSVC, release for the runs. Source: the selected Steam KH2FM build 15194255, validated at
each run; the install was only read. The script listing, `object_dump` and `motion_triggers`; no
new decompiles; no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`lst/B_LK120.lst`,
runs `lkF1`..`lkF6`).

## What the data and the script do

Groundshaker's (B_LK120) `atk_force_rush` makes object 1884 (`sysobj_appear`; B_LK130,
objentry type 3) into his block's +144. It starts that object's slot 151 and fades it out,
captures Sora into 252 and attaches him to it, then hooks a thread on Sora. While the object's
motion has not ended, the thread checks `obj_motion_check_range(object, 1)`: under range 0x10 it
makes attack 867 carrying Leap (495, sphere 500), else frees it. B_LK130's slot 151 (840 ticks
long) holds range 0x10 at frames 220..238, 312..330, 456..482 and 540..570. Groundshaker's own
set has no slots 148..151.

## What the room did

The room's spawner loaded the motions of made objects only for enemy types 4 and 21. B_LK130
(type 3) got none, so its slot 151 ended at once and the thread never made the attack. When its
set is loaded like an enemy's, the room adopts it as an actor of its own, which takes it out of
Groundshaker's world (`lkF5`).

## Changes

| Change | Where |
|---|---|
| A made object of type 3 (a boss part) gets its motion set as a part: it plays its own clips in its maker's world and is not adopted as a fighter | `test_room/summon.rs` (spawner), `enemy_battle.rs` (`made_part`, `load_made_part`), `enemy_script.rs` (clips) |

## Runs

All lion Sora (`KH2RW_TOUR_BODY=P_LK100`) on lk15 btl59 map 59, `atk_force_rush` forced every
700 ticks, Triangle mashed. A made-object probe was used and not kept.

| Run | Result |
|---|---|
| `lkF1` | captures 252 as before; no Leap |
| `lkF3`..`lkF5` (set loaded as an enemy's) | the part had its slot 151 (840 ticks) but left Groundshaker's world two ticks in, adopted as an actor |
| `lkF6` (as a part) | the part ran slot 151 in his world; Leap (495) offered at ticks 520, 612 and 756 of the first rush (its windows from 220 on) and 15 times in all, taken 15 times; captures 252 ×56, 253 ×15, 254 ×4, 255 ×7; no faults |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,344 tests |

## Uncertainty

- Nothing was compared with the installed game running.
- The part is not drawn by the room (it is faded out at once in this act) [U]; other bosses' type-3
  parts now play their own clips in their makers' worlds instead of none [I: the engine has one
  object list and no adoption].
- The tour forced the act; how often the fight reaches it was not measured.

## Verdict

PARTIAL. Groundshaker's Leap now comes from his script and his part's motion windows.

Next: trace Sidecar, B_EX400 and B_EX420.

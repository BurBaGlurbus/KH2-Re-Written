# T445 — Xigbar's return shot: Sora's frame triggers reach the scripts

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("Xigbar return
shots (find what sets the bullet flag)"); follows T442 and T444. Gate: combat and HUD (P19/P20
work); no gameplay gate moves. Prerequisites: T440 (Sora's motion to scripts), T442. Build: local
`main` at `4c98c30` plus this change, built in a private clone; package 0.1.2, Rust 1.99.0
Windows MSVC, release for the runs. Source: the selected Steam KH2FM build 15194255, validated at
each run; the install was only read. The script listing and T440's motion inventory; no new
decompiles; no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`lst/B_EX140.lst`,
`out/inventory3.txt`, runs `eh10G`, `eh10H`).

## What the script does

Xigbar (B_EX140): Warp Snipe (492, T442) runs L4438: the victim's AI object goes to his block's
+192, Sora is captured into slot 253, and a thread (L6106) waits until
`obj_motion_check_trigger(victim, 1)` holds. Then it sets the shot's +144 and +104, and the shot's
thread (L5183) turns the bullet back at Xigbar as attack 1320 carrying Warp Snipe 597 (sphere
5000, owner Sora). 597 chains on 492, which capture 254's range 26 opens.
`obj_motion_check_trigger(obj, n)` reads the object's frame-trigger pulses: frame events 9, 10,
0xb, 0xc set bits 0..3 (`motion.rs`). Trigger 1 is a kind-9 event in the clip Sora plays.

Break (491) is a REACTION shape in Xigbar's group 5, and 598 (chain 491) is both a group-6 shape and
the command on attack 1738, which 491's handler makes. No motion of his in the inventory and no
trap in his script turns on groups 5 or 6.

## Changes

| Change | Where |
|---|---|
| Sora's stand-in in a script's world gets the frame triggers his motion passed this tick: the clip's kind-9 marks become bit 0 (`Env::player_motion_pulses`) | `game/enemy/src/env.rs`, `world.rs`, `test_room/enemy_script.rs`, `enemy_battle.rs`, `summon.rs` |

## Runs

Both on eh10 btl57 map 229, `KH2RW_TOUR_ACTS=atk_charge_shot`, Triangle mashed.

| Run | Result |
|---|---|
| `eh10G` (every 400 ticks, 3,000 ticks) | Warp Snipe offered 4 times, not taken (why was not looked into) |
| `eh10H` (every 300 ticks, 6,000 ticks) | Warp Snipe taken 7 times; return shots carrying 597 came back, 597 offered 6 times and its press carried out on 10 ticks; captures 253 and 254 17 times each; no faults |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,344 tests (no new test: a pass-through) |
| `cargo build --locked --release -p main` | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- Sora's clips keep only frame events of kind 9 (`Clip::marks`); kinds 10..0xc (bits 1..3) do not
  reach the scripts [U].
- When the host's Sora update runs against the scripts in a frame was not traced; a mark counts
  on the tick his frame passes it [I].
- What enables Xigbar's groups 5 and 6 (Break 491, then the 598 shot) was not found [U].

## Verdict

PARTIAL. Warp Snipe's return shot (597) now comes from the script, as Xigbar's thread waits for
Sora's frame trigger. Break and 598 are open.

Next: Samurai Duel Stance, Groundshaker's Leap.

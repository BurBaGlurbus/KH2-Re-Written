# T603 — Crowds: what plays M_EX770's motion 243 (the sweep is Sparkle Ray), and the sweep seen in a tour

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12, briefed by the coordinator for burba's issue pass. Issue #186. Gate: battle (P19 work); no
gameplay gate moves. Prerequisites: T353 (the grab and the partner command), T482, T501, T596 (crowds, the sweep's
throw, the sweep tours). Build identity: detached worktree from local `main` `1ce0b1c8`, package 0.1.2. Source: the
selected Steam KH2FM build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t603\`
(`t603-notes.md`; the script listing `out\M_EX770.dis.txt` and `out\M_EX760.dis.txt`, made by `dis.py` from T596's
dumped script; decompiles `out\d1`..`out\d4`; searches `out\f1`..`out\f4`, references `out\r1`..`out\r4`; logs
`logs\`). Plain Ghidra 12.1.4 headless on T596's read-only project copy (`ghidra-kh2-t596`), no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t603\` (`hb17-sweep-a`, `-b`, `hb17-probe-c`, `hb17-sweep-d`,
`-e`, each with its `.jsonl`, `.out` and `.err`; `cargo-test.txt`).

## What the executable does

- **Motion 243 has one starter.** M_EX770's script starts its motion 243 only in the routine its trigger 11 (a
  reaction command taken on it) hooks onto Sora for command 28, Sparkle Ray: the robot plays 243 and Sora capture
  255, then 244 and 256. Command 27, Snag, hooks the jump and capture 252 that lead to act `rc_catch` and capture
  253 (T353). So the sweep (ATKP 68, made at 243's frame-14 effect 13) is Sparkle Ray. Nothing else in the script,
  no timer, distance, HP or signal, starts 243.
- **Command 28 is the partner's command.** Range 0x19 of Sora's capture 253 sets +0x18c bit 20 and +0x638 = 28
  (FUN_14040d810 case 0x19). The reaction search offers it at priority 0xcc with mode 7 (FUN_1404081c0).
- **What takes mode 7 was not found.** Triangle's press (FUN_1403b2340, FUN_1403b22d0) takes the slot only below
  mode 4 and buzzes modes 5 and 6, as T353 read it. A request reaches trigger 11 only through FUN_1403d7f30
  (called from FUN_1403b22d0 and the menu's FUN_1403b1e90), FUN_1403aa370 (the request's executor) or a script
  trap (FUN_14042c0d0). The menu paths (FUN_1403b21d0, FUN_1403b11e0, FUN_1403f22e0) read menu rows, not the slot;
  no compare of the slot's mode with 7 was found; M_EX770's script reads no pad. So how the game takes Sparkle Ray
  stays open [U].
- **Why earlier tours never saw 243.** The crowd tour never pressed Triangle, and it held Sora 50 above the floor
  each tick, so he was always falling: no control, which dims Snag (its record has flag bit 1).

## Changes (tour aids only; no game rule changes)

- `test_room::crowd`: `KH2RW_TOUR_CROWD_SWEEP=1` [tour aid]. The tour presses Triangle on the crowd's enemies'
  commands every 2 ticks. While an M_EX770's Snag shows dimmed it stands Sora beside that robot and lets him land.
  It stops placing him after the first command taken.
- `test_room::reaction_command`: with that aid, the partner's mode 7 command is sent on to the partner's trigger 11
  as a taken command would be (`reaction_partner_forced` in the log). This is the tour's step, not the game's (see
  above). The `reaction_offer` event also logs the offer's score.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS (every binary; the known-flaky `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` passed this time) |
| `cargo build --locked --release -p main` | PASS |
| hb17 sweep, `a` and `b` (`KH2RW_AREA_ENEMIES=1`, the aid without the stand-by, then without landing) | Snag offered in mode 5 only; not taken |
| hb17 `probe-c` (a temporary print, removed) | Snag dimmed because Sora has no control (always falling) |
| hb17 sweep `d` (1500 ticks) | PASS: Snag taken at 308, captures 252 and 253, Sparkle Ray (forced) at 316, robot motion 243 at 316, ATKP 68 live 330–425; `crowd_sweep` at 330: 8 members thrown and struck; 17 struck by the sweep in all |
| hb17 sweep `e` (1200 ticks, final build) | Sparkle Ray at 564, motion 243, ATKP 68 live 578–673, but 0 thrown: no member stood in the strip in front of Sora (1000 ahead, 200 to the side; FUN_140427220) |
| The crowd's update in `e` | 21.5 µs a frame on average, 135 µs at most |
| By hand, or against the installed game | NOT RUN |

## Uncertainty

- How the installed game takes Sparkle Ray (mode 7) is not known [U]; the runs force it.
- In `e` the aid left Sora free after a Snag that did not reach capture 253, so he had moved off before the next
  one. The tour aid is crude; it is not the game.
- The attack lived 96 ticks in both runs. That length, and the 600 ticks between capture 255 and the robot's motion
  244 in `d`, were not compared with the game.

## Verdict

PASS for the trace and for the sweep in a tour: members are thrown and counted when Sparkle Ray's ATKP 68 is live.
How the game takes the mode 7 command stays open.

## Next

#186: trace what takes the partner's mode 7 command (Sora's update with +0x18c bit 20, or the HUD's slot); compare
mu09 118's wave shot with the game.

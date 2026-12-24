# T629 — A new motion's ranges hold from its start (FUN_1403c8a40)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #155 (FUN_1403c8a40's ranges at a
motion's start; "a tour must show reaction offers don't change"). Gate: development of enemy motion in the test room;
no final gate is inferred. Prerequisites: T263 (the blend clock), T597, T628 (same worktree, committed first). T641
(unmerged, Sora's side of #155) does not touch this. Build identity: detached worktree from local `main` `a8a40764`
plus T628, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t628\t628-notes.md`
(no new Ghidra run: FUN_1403c8a40 in `research\issues-pass-20261111b\t597\out\d1`; FUN_14040e740, FUN_14040e960 and
FUN_14040e5c0 in `research\drive-magic-20261026\g\range\`). Runs under
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t628\runs\` (`lk15-b2`, `lk15-b4`, `bb15-b2`, `bb15-b2r`,
`bb15-b3`, `bb15-b4`, `ca09-b2`, `ca09-b2r`, `ca09-b3`; `offers.py` compares the reaction records).

## What the executable does

FUN_1403c8a40, the start of a motion, calls FUN_14040e5c0 (the range flags reset, the motion's reaction-group words
cleared, a battle object's pattern words zeroed) and then, blended or not, FUN_14040e740 on the new motion's trigger
table at its start frame: every range that holds there is applied at once (FUN_14040d810). So the rest of the frame
after a script starts a motion (its own later reads, the movement, the reaction offers, the hits) sees the new
motion's ranges. Without a blend it then fires the start frame's events (FUN_14040e960, already ported in T263).

The rewrite applied the new motion's ranges only at the next tick's clock step (`begin_tick`), so for the rest of the
starting frame the last motion's ranges held.

## Changes

- `Sysobj::motion_start` calls `ranges_at_start`: `dispatch_ranges` (FUN_14040e5c0 + FUN_14040e740) at the start
  frame. What FUN_14040d810 does to the object itself is done at once (the flag words, the reaction groups, the pattern
  bits, speed and parameter); its other kinds go to the effect queue and are carried out with the next tick's effects
  [I], as frame events already were.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo test --locked` | PASS (with T628, `cargo-test.txt`) |
| Unit test `a_new_motions_ranges_hold_from_its_start` (blended and not: range 0x1d, a reaction group and a pattern bit on at once, the last motion's range 0x26 gone, a later range not yet) | PASS |
| Reaction-offer tour, Groundshaker (lk15 59/59, RC mash, 2500 ticks), before `lk15-b2` / after `lk15-b4` | PASS: the 16 offer, take and execution records are identical tick for tick |
| Reaction-offer tour, Xaldin (bb15 82/97, RC mash, 2400 ticks), before `bb15-b2`, `bb15-b2r` / after `bb15-b3`, `bb15-b4` | CHANGED: the same commands in the same order (649 offered and executed, then 647, three times), but later. Relative to the battle start, both before runs start `atk_brush` at 403 and offer 649 at 405; both after runs start `fly_walk` (motion 1, 11 ticks) at 403, then `atk_brush`, and offer 649 at 415; the later rounds drift further (1169 -> 1212, 1780 -> 1875..1879) as each brush is preceded by the walk. The two before runs differ from each other only after 405 (hit timing), so the walk is this change, not noise |
| Port Royal ca09 (7 enemies) | Not usable: two runs of the same build already differ (spawn order and timing) |
| Which native Xaldin's think reads to pick `fly_walk` | NOT TRACED (the rewrite has no script call trace) |
| Against the installed game | NOT RUN |

`docs/progress/coverage.json` is unchanged.

## Uncertainty

- The exe order is clear from FUN_1403c8a40, but whether Xaldin's walk before each brush is what the game does was
  not checked: it follows from his think reading the new motion's range flags in the frame it starts it, which the
  exe would also see, unless the rewrite's flag bookkeeping differs elsewhere (the reason the first try was dropped).
- Range kinds that reach other systems (0xa, 0x14, 0x16, 0x17, 0x1c, 0x21, 0x33) are queued and done next tick,
  together with that tick's own evaluation; the exe does them in the starting frame.
- The issue's condition that reaction offers don't change is met for the Groundshaker and not for Xaldin, whose offers
  come about 10 ticks later per round. This change is its own commit so it can be dropped without T628.

## Verdict

PASS for the port and the unit test; the issue's tour condition is only partly met (offers unchanged on lk15, later on
bb15 by Xaldin's added walk). Not compared with the installed game.

## Next

#155: trace which native Xaldin's think reads after starting a motion (a script call log), and compare his first
decision with a capture of the game; keep or drop this commit on that result.

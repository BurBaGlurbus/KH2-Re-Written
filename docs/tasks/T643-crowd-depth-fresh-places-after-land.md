# T643 — Crowds: the townspeople's depth state on the PC, fresh places for each make, the motion after the captor's land motion

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #186. Gate: battle and events
(P19/P23 work); no gameplay gate moves. Prerequisites: T596, T603, T620 (the crowd shots, Sparkle Ray's land
motion), T636 (the event player's scene frame). Build identity: detached worktree `kh2-pass3-b` from local `main`
`8855460f`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run; the
install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t643\`
(`gh.cmd`, `batch*.cmd`; decompiles `out\d1`..`out\d7`; vtables `out\vt1`, `out\vt2`; searches `out\f2.txt`,
`out\f3.txt` from `scripts\FindMulti.java`; constants `out\dd1.txt`; references `out\refs1.txt`; logs `logs\`). Older
decompiles read again: `research\drive-magic-20261026\g\range\`, `issues-pass-20261113\t620\out\d1\`. Plain
Ghidra 12.1.4 headless on the read-only project copy `ghidra-kh2-t596`, no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t643\` (`run-event.ps1`, `run-hb17.ps1`; `mu118`, `mu118full`
with `.out` / `.err`; `hb17-land` with `.jsonl`; `test-full.txt`, `cargo-*.txt`).

## What the executable does

- **The +0x80 / +0x81 bytes do nothing on the PC.** FUN_1404d7ed0 turns them into draw flags 0x800 / 0x400 and
  hands the flags to FUN_1404ae220 with each point. FUN_1404ae220 stores them in the packet (+0x38); the packet is
  drawn at once (FUN_1404ae9b0, the flags' bit 7 is clear) and FUN_1404ae9b0 reads only the 0x10 bit there (TEST
  0x3000d, depth test "always", around the draw). A one-pass search of every instruction for 0x800 / 0x400 operands
  and for the packet's +0x38 / +0x39 found only setters in the draw code (FUN_1404bbdb0, FUN_1404c99c0 build the same
  flags for other programs), no reader. The GS registers map to D3D11 as: TEST (FUN_1404724e0) gives the alpha test
  and ZTE / ZTST → depth enable / func (DAT_1405e6480: NEVER, ALWAYS, LESS_EQUAL, LESS); ZBUF's ZMSK (bit 32,
  FUN_1404733d0 / FUN_140472740) gives depth write. The effects' TEST is 0x7000d (DAT_1405fa950: alpha "greater 0",
  depth test on, GREATER → D3D LESS), so the crowd is depth-tested in both of the draw's paths.
- **Depth write.** A group whose +0xb byte is 0xff sets flag 0x100; FUN_1404ae220 then hangs ZBUF DAT_142b1f190
  (ZMSK clear, FUN_1404af5e0) on the draw, otherwise DAT_142b1f100 (ZMSK set, no write). Over 1000 live records
  (DAT_140b60264, the count FUN_140411b90 hands the draw) with every point's group 0xff, FUN_1404d7ed0 batches the
  points (FUN_1404d7b80) and draws with ZBUF DAT_142b1f190 itself.
- **mu09 118's townspeople.** Their program's +0x80 / +0x81 bytes are 0 (draw flags 0), every group 0..5 has +0xb
  = 0xff, and the crowd holds 5856 records: the batch path, depth test and write on. So they never draw over the
  map. Since T636 the crowd stands where the event means it to: on the courtyard below the palace terrace, in front
  of the far wall, seen past the party in the crowd shots (`mu118\event-02.png`, `mu118full\event-00.png`). T620's
  "hidden by the wall" was the old event player's frame, not the draw.
- **Each make draws fresh places, in a fresh pool.** SeqMob (FUN_1402d23b0) makes a new crowd object after a
  SeqLeave took the old one. Its vt+0xf0 (FUN_1403e5990 for CROWD_N_MU060, FUN_14041eed0 for CROWD_EVENT) walks the
  cells (FUN_140412820), each moved within its cell by three steps of the game-wide generator DAT_140783ca0 (·0x10dcd,
  FUN_140412bf0), the townsperson's kind by one more. The crowd's exit (vt slot 6, FUN_14041f350) drops its pool's
  user count (FUN_14041f880, +0xc00); at 0 the pool goes (vt+0x38), so the next make finds none (FUN_14041f660) and
  makes a pool of 6000 records again: every make has all 5856 members.
- **After the captor's land motion.** FUN_1403cb940 plays the land slot through FUN_1403c7190 (the captor's set,
  ctl+0x160, T620) and then FUN_1403c8310(ctl, 0, 0, 0, 0): motion 0 queued with no blend and the entry's flag
  (+0x70) 0. When the land motion ends FUN_1403c6740 pops it into FUN_1403c88c0 → FUN_1403c8cd0, which takes the
  slot from Sora's own sets (ctl+8, then ctl+0; FUN_1403c7c50's stance table) and clears ctl+0x160. So it is
  Sora's own motion 0, his idle, not the captor's. (The flag-1 path, which keeps ctl+0x160, is not this one.)

## Changes

- `cutscene::load`: each SeqMob that starts a span places the crowd again from the event's generator, into a full
  pool (`EventCrowd::placements`: place, yaw, members per span).
- `cutscene::crowd_shots`: `Placement`, `span_at`, `made`; the old `renew` / `standing` (first places again) are
  gone. `cutscene::fx`: a crowd standing up again takes its span's placement; `event_crowd_made` is logged, and the
  first-show line gives the draw flags and the depth-writing groups.
- `effect::prize`: reads the parameter block's +0x80 / +0x81 bytes (`Prize::flags`) and each group's +0xb
  (`depth_writers`), with what the PC does with them in the docs. The draw itself is unchanged: the room's effect
  material already tests depth.
- `test_room::sora_capture`: the land motion queues Sora's own motion 0 behind it (`AFTER_LAND`).
- `player`: a unit test, a captured motion with motion 0 queued ends in his idle (without, a ground scripted motion
  holds on).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (`cargo-fmt.txt`, `cargo-clippy.txt`) | PASS |
| `cargo test --locked --no-fail-fast` (`test-full.txt`) | PASS (every binary); new: fresh places per make, span lookup, the queued idle, the depth-writing groups |
| `cargo build --locked --release -p main` | PASS |
| mu09 118, map shown, captures 700 / 1100 / 2130 / 2600 / 2800 (`mu118`) | PASS: the townspeople fill the courtyard below the terrace in the crowd shots (1100, 2130, 2800), under the wall, not through it; none at 2600 (after the leave at 2562) |
| mu09 118 to its end (`mu118full`, captures 1060 / 1600 / 1790 / 2000 / 6450) | PASS: draw flags 0, groups 0..5 write depth; eleven makes of 5856 members each, every one at new places (`event_crowd_made`, first member at x −8867, −8961, −8936 … for spans 1, 2, 3 …); the wave turns all 5856 at 2120–2152 |
| hb17 sweep tour, 1620 ticks (`hb17-land`) | PASS, but the new step was not reached: Snag twice (captures 252/253 at 329/331 and 1447/1462), landing plays 254 from the robot's set with motion 0 queued (373, 1496), and both times Sparkle Ray is taken the next tick, so the sweep (255) replaces the queue before 254 ends; the sweep, the throws and the release (256 at 494) as in T620. Sora's idle after an untaken land motion is covered by the unit test only |
| Against the installed game, by hand | NOT RUN |

## Uncertainty and what is not built

- The exe's generator is shared with the whole game, so its places differ from the rewrite's [I]; only "fresh each
  time" is ported.
- The search for readers of 0x800 / 0x400 looked at instruction operands; a reader that builds the mask another way
  would be missed [U]. Nothing in FUN_1404ae220 / FUN_1404ae9b0 / FUN_1404ad7b0 / FUN_1404ada10 reads them.
- Depth write for the crowd (the batch path, groups with +0xb 0xff) is not built: the room's effect material tests
  depth without writing it, so overlapping members draw in list order rather than by depth.
- Two crowds of one objentry standing at once would share a pool; the remake takes a whole pool [not built].
- FUN_1403c88c0's special case for slot 0 (a stance change plays slot 6 first) is the room's idle as before.

## Verdict

PASS for the trace and the change: the depth-state bytes do nothing on the PC and mu09 118's townspeople are
depth-tested (they stand in the courtyard, visible, since T636); each make draws fresh places in a full pool; after
the captor's land motion Sora plays his own motion 0. Not compared with the game.

## Next

#186: depth write for the crowd batch; compare the sweep's length and the hold with the game.

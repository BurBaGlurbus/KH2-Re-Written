# T596 — Crowds: eh_event_140's 32-bit texture, the frame byte tag 200 clears, the charge and sweep tours

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, briefed by the coordinator for burba's issue pass. Issue #186. Gate: battle and events
(P19/P23 work); no gameplay gate moves. Prerequisites: T481, T482, T501 (crowds, members, event crowds), T590
(event actors drawn again), T595 (the event PAX fallback). Build identity: detached worktree from local `main`
`331f1d2e`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run; the
install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t596\`
(`t596-notes.md`; decompiles `out\d1`..`out\d5`; references `out\r1.txt`..`out\r3.txt`; logs `logs\`). Plain
Ghidra 12.1.4 headless on a private read-only project copy (`ghidra-kh2-t596`), no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t596\` (`eh20-load2`, `eh20-140-a`, `mu09-118-a`, `-b`,
`-d`, `-e`, `-nobg`, `hb17-sweep-a`..`-d`, `he09-charge-b`, each with its `.out` / `.err` or `.jsonl`; dumped
files and the he09 set listing are private there too).

## What the executable does

- **The PC draws a DPD texture from its remaster page, whatever its format.** FUN_1404aecd0 groups the DPD's
  textures by the header's buffer word and asks FUN_14012aa20 for the page keyed by the texels' offset, with the
  header's width and height; the format word (+6) is never read there. `eh_event_140.pax` holds one PSMCT32
  texture (128 x 64, no palette); the reader took PSMT8 only and refused the PAX.
- **A crowd record's +0x17 is its flip-book frame.** FUN_1404118e0 sets it to 0xff. A type 0 pool (FUN_140411840;
  FUN_14041f660 passes 0) hands the record to the point draw as FUN_140412450's point: +0x14 group, +0x15 alpha,
  +0x16, +0x17 at the point's +0xc..+0xf. FUN_1404d7ed0 (program 203) draws the group's frame at +0xf (0xff
  starts a looping shape at random) and steps it; FUN_140411ea0 copies the stepped byte back to +0x17 after the
  record's callback. So tag 200 (FUN_1403e5c80: group + 1, +0x17 = 0) starts the new group's flip-book at its
  first frame. +0x16 (0xff, FUN_14041e940) lands in the point's +0xe, which program 203 does not read.
- **The sweep.** M_EX770_RAW's script has one `attack_new(68, -1, 0)` with `set_radius(100, 0)` in a routine its
  trigger-16 (motion effect) handler passes, with effect 72, to a helper when the effect id is 13. Effect 13 is
  the frame-14 trigger of motion slot 243. ATKP 68 is a power-1000 blow.

## Changes

- `data::object_effect`: `read_texture` reads PSMCT32 as well as PSMT8 (`decode_psmct32`: RGBA with the PS2
  alpha scale); 1 test on synthetic bytes. `eh_event_140` loads with its effects (T595's fallback stays).
- `enemy::crowd`: `Member::frame` documented as +0x17; `wave` starts the new group at frame 0; its test checks it.
- `cutscene::fx`: event crowd members draw with their own group (+0x14), not their kind's, so tag 200's change
  shows; the wave logs its start and how many members it turned.
- `test_room::crowd` (tour aids): `KH2RW_TOUR_CROWD_END` lengthens the tour, `KH2RW_TOUR_CROWD_DEFEAT_EVERY`
  strikes one more crowd enemy each n ticks, Sora's HP is kept above a third; `crowd_sweep` logs a live ATKP 68
  and what it threw; `crowd_tick` counts divers and thrown members.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS (every binary; the known-flaky `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` passed this time) |
| `cargo build --locked`, smoke `cargo run -p main --locked -- --frames 180` | PASS (exit 0) |
| New unit tests: a PSMCT32 texture's texels and alpha, truncation, PSMT8 still read, other formats refused; the wave's frame reset | PASS |
| eh20 140 (`--load-only`, then captures) | PASS: loads with `eh_event_140` (14 elements); the Dusk crowds are drawn at 700 (`eh20-140-a\event-07.png`) |
| mu09 118 (captures 700..6000 and around the wave) | PASS for drawing, see below: 5,856 townspeople drawn, tag 200 at frame 2120 turned all 5,856 |
| M_EX660 charge, he09 program 193 entrance 8 (round 8, set b_a8, argument 2 = 100) | PASS: 98 members, the charge on; one or two dive at Sora as each crowd enemy falls; signal 0x9d at tick 1170 when the 98th fell (`he09-charge-b.jsonl`) |
| M_EX760 sweep, hb17 (`KH2RW_AREA_ENEMIES=1`, 1200–1800 ticks, four runs) | NOT SEEN: M_EX770 was made from the crowd and shot, but never played motion 243, so no ATKP 68 attack was made |
| By hand, or against the installed game | NOT RUN |

## mu09 118

Actors now show (T590). The townspeople are placed from the event's own data (SeqMob and the crowd actor's
placement agree: the crowd 1800 below and 12850 ahead of the event origin, a 18000 x 11500 box, 6000 cells) and
are inside the view in many shots, but always behind the palace's wall and doors. With the map hidden
(`--bg-mask 0`, `mu09-118-nobg`) they show as a field of figures at the wave. The map has no collision under
them (as T501 found), so they keep the record's height. Nothing was found wrong; whether the original shows
them in a shot (for example by hiding a map part) was not compared.

## Uncertainty

- PSMCT32 alpha is scaled as a palette entry's (0x80 = opaque) [I]. Other formats in installed DPDs were not
  surveyed; they are still refused.
- That the M_EX660 / M_EX760 pools (FUN_14041f5f0) are also type 0 was not disassembled; event crowds are.
- What makes M_EX770 play motion 243 is not traced, so the sweep (the throw and the struck count) is checked by
  unit tests only.
- The charge tour strikes enemies by a tour aid every 10 ticks, not by play.

## Verdict

PASS for the change: eh_event_140 loads with its effects; +0x17 is the frame byte and tag 200's reset is
ported; event crowds draw their own group; the charge runs to signal 0x9d in a tour. The sweep stays unseen.
#186 stays open.

## Next

#186: trace what plays M_EX770's motion 243 (its script's action table) and tour the sweep; compare mu09 118's
wave shot with the game.

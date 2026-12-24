# T482 — Crowds: members that run, scatter, leave and turn into enemies (#186)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08, requested by burba through the project coordinator ("continue" on #186).
Follows T481. Gate: field objects and battle (P19/P24 work); no gameplay gate moves. Build: local
`main` at `7bb7940c` plus this change, built and checked in a private export of HEAD (the shared folder
held other sessions' unfinished work). Source: the selected Steam KH2FM build 15194255, validated at
each run; the install was only read. Plain Ghidra 12.1.4, headless, read-only project copy.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-cmk\` (`crowd-spec.md`, decompiles
`out\d3`, `out\d5`..`out\d7`, constants `out\k2.txt`, `out\k3.txt`, runs `run-hb17f`, `run-hb17j` and
their `.jsonl` logs).

## What the executable does (translated in `enemy::crowd`)

- Every crowd record runs a callback each frame. M_EX760: stand (FUN_140426c30), run back in or
  stay hidden into the enemy it made (FUN_1404267f0), scatter away from Sora at 30 for 12 frames
  (FUN_140426ff0), be thrown by a sweep (FUN_140426a80: 60 out, 30 up, 0.95 drag, 0.4167 gravity to
  30, a 4-frame fade), leave sideways out of view (FUN_140426be0), come back round the camera as a
  real enemy once fewer than 50 members are left (FUN_140426e50).
- A member within 700 of Sora makes its real enemy where it stands (FUN_1404270b0 → FUN_14041ea20:
  the object factory with the table's objentry, lowered by the table's height, turned to the camera,
  argument 1 = 1000 under 300 left; a rare kind waits while two live; an out-of-view enemy is taken
  away first, FUN_14041f730). Without one made it scatters under 400.
- FUN_140427d30: a group is within reach under 1800 flat of Sora (the nearest always); a member
  nearer the camera than Sora, under 1000 ahead, is hidden. The crowd holds no more than 1000 less
  the live enemies (FUN_1403db9d0) and the struck; the rest are taken from the farthest groups
  (FUN_140427480). Message 0x4b counts one struck (FUN_140426600).
- M_EX660 with spawn argument 2 = 100 charges (FUN_140425370): the 30 members nearest Sora are kept
  each frame (FUN_140425e10); on 0x4b the nearest unsent one dives at Sora (from 100 left; before that
  it fades, FUN_140425590) and the crowd counts down; the last raises signal 0x9d (FUN_140425200).
  While fewer M_EX660_RAW live than the crowd has left, one tries to come in each frame 1000 above a
  floor point ahead of the camera (FUN_140425ed0).
- The spawn cooldown DAT_142aea8f0 is written (FUN_14041ea20) but never read.

## What changed

- `enemy::crowd`: the member states, the groups and counts, the M_EX660 charge and spawn, a `Host`
  for what the game round them owns; 11 unit tests.
- `crate::crowds`: groups and counts per pool, spawn arguments, the crowd's enemy kinds handed to the
  enemy read-ahead (`enemy_prepare`), so a made enemy is never read on its frame.
- `test_room/crowd.rs`: the host (frustum test of FUN_14041eb30's box, the gallery's summons with
  serials so the area's AI arms them, standing enemies, the map's floor, mission signals), message
  0x4b from a crowd's enemy that reaches 0 HP, freeing a crowd's enemy that leaves. The tour stands
  1000 out, then in the group, and strikes one enemy down at tick 200 [tour aid].

## Checks

- `cargo fmt --all --check`, `cargo clippy -p main -p enemy --all-targets -- -D warnings`, `cargo test
  -p enemy` (220) and the `main` crowd tests: PASS (private export of HEAD).
- hb17 `--crowd-tour`, area enemies off: 648 members, update 17.7 us a frame on average (75 us most).
- hb17 `--crowd-tour` with `KH2RW_AREA_ENEMIES=1`: real enemies come out one to three a frame up to
  the room's 32 actors; the one struck at tick 200 is counted (killed 1); update 18.1 us on average
  (94 us most); the only hitches are the load's (ticks 0 and 8), as in the run without enemies.

## Not built / not run

The sweep's attacks (objects of kind 0x44, FUN_140427220's journal counters 0x404 / 0x405 and the
mission count) [U: which attack those are]; the in-event branch of FUN_1404270b0 (the room has no
event state, `in_event` is false); CROWD_EVENT (sub types 10, 11, 14) and CROWD_N_MU060 (15), which
only events place; the M_EX660 charge and its signal 0x9d in a run (mu07's spawns have argument 2 of
0, he09's b_a8 and b_k5 have 100: not toured). `rand()` in FUN_140425ed0 is the engine generator here.

## Verdict

PASS for the member states, the counts and the conversion in hb17; PARTIAL for #186 as a whole
(event crowds and the sweep remain).

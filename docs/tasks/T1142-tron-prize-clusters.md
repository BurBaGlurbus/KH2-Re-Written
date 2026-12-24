# T1142 — Space Paranoids: the data clusters (`PRIZE_TR`) scripts drop, Sora takes and a boss draws in (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the enemy script engine's services and the field prizes in the test room only; no gate moves. Prerequisites:
T321 (the prizes' flight), T701 (the mission gauges), T550 (the Struggle/Coliseum prize list). Build identity: local
`main` at `41194746` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside
the checkout (another thread's uncommitted edits were in the working tree; this change touches none of their files).
Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g61sp\`, `trp1` .. `trp17`: FUN_14042c9e0, FUN_1404313a0, FUN_140431430,
FUN_14042a980, FUN_14042a9d0, FUN_14042a920, FUN_1404129d0, FUN_140412d40, FUN_140413f00, FUN_140413a80,
FUN_140413540, FUN_1403dc500, FUN_140413650, FUN_14042a8d0, FUN_1403dc650, FUN_1403fb3a0, the container's vtable and
the template at 0x1405d5cc0); the disassembled `B_TR000`, `F_TR020` and `M_EX610_RAW` scripts and the spawn list in
`research\enemy-1to1-20261027\runs-20261031\`; the extracted `00objentry.bin`; the runs
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\runs\trp1` .. `trp5`.

## What was left

#61's list of stubbed services: "the TR prize container (`obj_scatter_prize_tr`, `prize_get_all_tr`)". Also,
`prize_appear_tr` (1:279) was read as `prize_appear`, so the Hostile Program (`B_TR000`) dropped prize table rows 3
and 4 where the game drops its clusters.

## What the game does

- `PRIZE_TR` (objentry 0x74b) is a prize container, class 0xc (FUN_1404129d0 → FUN_14042a920). It is placed where the
  scripts use it: tr00, tr01's battle 51, tr03's battle 54 and tr04's battle 55 (the Hostile Program).
- 1:278 (at the object) and 1:279 (at a vector, a NaN word read as 0) make `args[1]` prizes from template 0x1405d5cc0.
  That template is group 0 of `obj/PRIZE_TR.mdlx`, centre 31.0 high, with sounds 0x29 (bounce) and 0x2a (pickup).
  - `F_TR020` drops 4 when struck and 5 when it breaks.
  - `M_EX610_RAW` with unit argument 10 drops 10.
  - The Hostile Program drops 3 or 4 at a time.
- Each prize lives 900 ticks. In its last 12 it stops being taken and fades (FUN_140413a80).
- Until then, container slot 44 (FUN_14042a8d0 → FUN_1403dc650) lets Sora take a prize that has started to fall and is
  in the field prizes' reach. It then flies into him (FUN_140413650 mode 0), and FUN_1403fb3a0(1.0, 0) adds 1 to the
  running mission's gauge 0. In tr04 that gauge is the mission's "CLUSTERS".
- 1:327 sends every prize not taken yet into the object (FUN_14042a9d0). The Hostile Program calls it on itself
  after its motion 240 starts looping.

## Changes

- `enemy::traps::service`: 1:279 is now `prize_appear_tr`. 1:363 and 6:1 stay `prize_appear`.
- `enemy_script`: `tr_prizes` and `tr_take_all` hold the three services' requests. `enemy_battle_hits` turns them into
  prizes (`struggle_orbs::tron_spawn`) or sends them (`tron_take_all`).
- `struggle_orbs`: the shared prize list gains `OrbModel::Tron` and `Taker` (an actor read live, or a place). A cluster:
  - falls and bounces;
  - is taken by Sora by FUN_1403dc500's reach from its centre (Draw included), playing its pickup sound;
  - adds 1 to gauge 0 while the mission runs;
  - fades for its last 12 ticks and goes at 900.
- `drive_room` and `room_load` load `obj/PRIZE_TR.mdlx`, and `drive_fx` draws the clusters from it.
- `drive_fx`: in each layer, alpha-blended batches now draw before additive ones. The cluster's sprite is a dark,
  alpha-blended disc with additive glow over it. The batches all sit at the scene's origin, so their order had been a
  tie, and the disc covered the glow.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| tr04, battle 55 / map 55, bosses on, combat tour (`trp1`, `trp5`) | PASS. The Hostile Program drops 3 clusters at a time (13 drops in 1800 ticks). The model loads. Sora takes 4 by tick 1641, and the CLUSTERS gauge goes 0 → 1 → 3 → 4 |
| The clusters on screen (`trp1`, then `trp5` with the draw-order change) | FAIL, then PASS. `trp1` showed black discs only. In `trp5` they are dark spheres with orange circuit glow, a white core and a blue rim |
| `prize_get_all_tr` (the Hostile Program drawing them in) | NOT RUN: the runs did not reach the act that calls it |
| `F_TR020` and `M_EX610_RAW` drops (tr01 battle 51, tr03 battle 54) | NOT RUN |
| Other effects after the draw-order change | NOT RUN: only the clusters were looked at. The change decides only ties between alpha-blended and additive batches in one layer |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] Sora's state test before a take (FUN_1403ba720) is read as the Struggle's free test (not down, not reeling).
- [I] The middle a cluster flies into is the taker's place raised by Sora's body lift, as for the Struggle's orbs.
- [I] The remaster scales the gauge's gain by the frame time for TR04_MS104 and others; that isn't carried over.
- [I] The container exists only where `PRIZE_TR` is placed. The rewrite doesn't check this; every script that calls
  these services runs in a room that places it.
- 1:363 calls a different container (FUN_14042ad40, class 0x10), and it is still read as `prize_appear`.

## Verdict

PASS for the change: Space Paranoids' clusters drop, draw, are taken and fill the mission's gauge. The take-all call
was not reached in a run.

## Next task

#61: 1:363's container (class 0x10); a run that reaches the Hostile Program's take-all.

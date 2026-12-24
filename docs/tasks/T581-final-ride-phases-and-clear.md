# T581 — Final ride (Xemnas's dragon): Megalaser, Energy gauge, rail phases and the clear (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread (issue #171, the dragon ride 1:1 with the Steam PC
KH2FM), briefed by the coordinator to resume the stopped session's worktree. Gate: development of the final ride
(issue #171); no final gate is inferred. Prerequisites: T490 (minigame crate, `MG_EHSidecar` ride, vehicle deck),
T140 (game over), T206 / T317 (boss fights, mission scripts). Build identity: worktree branch `wt/dragon-ride`
(`%USERPROFILE%\kh2-dragon-wt`) on `39294601`, package 0.1.2, not merged into `main` and not pushed by the
coordinator's order. Source: the selected Steam KH2FM install, read only and validated by the room on every run (its
log reports the source as `quarantined_unqualified`, as for earlier rooms); no other build was used.

Private evidence (outside the checkout): dragon-ride decompiles in
`%LOCALAPPDATA%\KH2FinalRewrite\research\dragon-ride-20261111\out\` (plain Ghidra 12.1.4 headless, read-only project
`ghidra-kh2-e2`, no MCP): `d1` (FUN_1403fdce0, FUN_1403fe320, FUN_1403fe6f0, FUN_1403ff000, FUN_140430ff0,
FUN_140431000), `d2` (FUN_1403d2fe0), `d3` (FUN_1403ce980, FUN_14040a8e0), `d4` (FUN_14042dcf0, FUN_1403d3f10),
`d5` (FUN_1403dbaf0, FUN_140410af0, FUN_1403f8c60), `d6` (FUN_1404117a0, FUN_1403d2e80). Script listings:
`research\rc-enemies-20261107\lst\B_EX330.lst`, `B_EX270_SIDECAR.lst`, `EH_G_EX290.lst`; the earlier spec
`research\minigames-20261107\sidecar\sidecar-spec.md`. Runs: `%USERPROFILE%\kh2-issues-out\dragon\` (`d9`..`d21`).

## Changes

Checkpoint `5add5f5e` (the stopped session's work, committed as found):

- **Spawn-point switches.** `unit_enable` / `unit_disable` (FUN_140431000 / FUN_140430ff0) turn the area's spawn
  points on and off, so the dragon's phases bring in and stop their gauge-enemy waves (units 98..104).
- **Shared Drain flag.** `teamwork_alloc(50, 48)`, the block B_EX270_SIDECAR and EH_G_EX290 share: +32 is set while
  the Drain's effect lives; an enemy shot it takes sets +36 and fills the mission's Energy gauge
  (`mission_add_gauge(5, 0)`); the vehicle clears +36.
- **Megalaser.** With the gauge full the deck's record 1 offers Megalaser (655); taking it fires the two sweeping beams
  (a core line 0..2000, radius 300, ATKP 1711; a long line 10000..35000, radius 1000, ATKP 1709) and resets the gauge.
- **Ride placement.** Sora is held in the rail's view; script `effect_pos` applies the y/z rotation (shared code).

This task:

- **The rail state the traps read.** `eh22_path_is_moving` and `eh22_path_get_point` read the ride object itself
  (DAT_142b59840 +0x120 / +0x118; FUN_140553ef0, FUN_140553ec0). `eh22_path_play` (FUN_1405540d0) only records a
  request that task A starts on the next tick, so the script's walker now mirrors the ride (state, record, section,
  time) after every tick instead of keeping its own copy. Before, a play the dragon asked for never showed as moving,
  so each break routine ran on without waiting for its section.
- **`obj_dead` for a boss.** FUN_14042dcf0 → FUN_1403d3f10 runs the class's virtual +0xb0 unless +0x9b8 bit 2 is
  set. For the boss class that is FUN_1403f8c60: the BTLOBJ death (FUN_1403dbaf0 → FUN_1404117a0, which starts the
  script's `dead` act; FUN_140410af0 → FUN_1403d2e80 sets the bit), effect 0 on it, then FUN_1403aabe0(4, entry id).
  `obj_dead` on a living boss now runs `Object::die`, so the dragon's last break (B_EX330 word 8560) posts signal 4 and
  the mission (`ms_boss`) clears. Other classes, and a boss already dead by HP, are finished at once as before [I: their
  +0xb0 routines are not traced here].
- **Tour aid.** `KH2RW_RIDE_TOUR_BREAK=<ticks>` now leaves the dragon's next part at 1 HP and strikes its own target
  shape once (ATKP 1709), so the break goes through the script's OBJ_DAMAGE (`sheet_hp(n) == 0` while W4256 is that
  part's phase) instead of emptying the pool where no hit would follow. Only the boss whose fifth part pool has a
  maximum is worn. `KH2RW_RIDE_LOOK=1` (debug) turns the view from the rail eye to the tail shape;
  `KH2RW_RIDE_DEBUG=1` also logs the rail matrix's axes.

What the dragon script does, read from B_EX330 (for the next reader): OBJ_DAMAGE breaks part n when `sheet_hp(n)` is
0 and the phase word W4256 matches — tail (pool 1, phase 1), right cannon (2, 2), left cannon (3, 3), right wing (4,
5), left wing (5, 6); phase 4 is napalm, then `moveto_r_wing` (W4260 = 0) or `moveto_l_wing`. Each break disables
its wave's units, sets the next phase and plays a rail section: tail → section 0 forward, right cannon → 1 forward,
left cannon → 2 forward, right wing → 3 backward, left wing → 4 backward and `obj_dead`.

## Runs (tour: Drain / Laser every 80 ticks, Megalaser when offered; part break every 600 ticks)

| Run | What it showed |
| --- | --- |
| `d15` (before this task) | Tail broke; section 1 played to its end; later forced breaks did nothing (pool emptied, no hit) |
| `d16` (9000 ticks) | All five parts break in order; sections 1, 2, 3, 4, 3 (back), 5, 4 (back) finish; units 99/100, 101/102, 103/104 come and go on the script's cues |
| `d17` (12500 ticks) | Same; after the left wing the dragon freezes at the end of motion 171: `obj_dead` only removed it; no signal 4, no clear |
| `d18` (to the clear) | Left wing at 8400 → `dead` act 8649 → `mission_signal` 4 with argument 2189 (0x88d, B_EX330) → `mission_end` (clear sound 52 = the mission record's 0x34) → `mission_clear` 8713 |
| `d19` (`KH2RW_RIDE_LOOK`) | The dragon model draws (the tail shape fills the frame) |
| `d20` (300 ticks) | The plain rail camera at the opening shows the dragon ahead, tail toward Sora, gauge enemies around |
| `d21` (`KH2RW_TOUR_DEFEAT=400`) | A KO on the ride starts the standard game over (`game_over_start`, Load, Screen) |

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` (worktree) | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` (worktree) | PASS |
| `cargo test --locked` (worktree, 36 suites) | PASS: 1620 tests |
| `cargo build --locked --release -p main` (worktree) | PASS |
| `obj_dead` tests: a living boss posts signal 4 once and keeps its dead act; an ordinary object is finished at once | PASS |
| Ride start → five breaks → rail sections → clear, in the room (`d18`) | PASS with the tour aid (part breaks forced by single hits) |
| KO on the ride → game over (`d21`) | PASS (forced KO, not by the dragon's attacks) |
| Side-by-side with the installed game | NOT RUN |

## Uncertainty and what is open

- The breaks in the long runs are tour-forced (one hit on a 1-HP part). Only the tail was seen breaking by real play
  (a Megalaser in an earlier run took it 120 → 24 HP; `d16`'s tail break came from the tour's Megalaser on a worn
  pool). A full run by Laser, Drain and Megalaser alone was not made.
- Presentation is not 1:1. Later in the fight the dragon's motions take it out of the rail camera's view (captures at
  3000, 6000 and 8600 show no dragon), and Sora sits near the top of the screen from the first carry (the first tick's
  previous rail matrix is the identity). Neither was compared with the original. The vehicle (B_EX270_SIDECAR) and
  Riku are not drawn; the Megalaser beams and the Drain's effects 7 and 8 are not drawn either.
- The ride's opening section (time 0 until the tail breaks) holds still: nothing in B_EX330 starts `next_path`
  (move_next) by name, and its starter was not found.
- Laser shots aim at the nearest target shape within 500..5000 (the searcher's angle test and order are not read).
- Sora's damage from the dragon is light (ATKP 279, HP 20 → 18 in `d18`); a KO by the dragon's own attacks was not
  run.

## Verdict

PARTIAL. The fight's rules now run from the start to the clear in the room with tour help, and a KO fails it to the
game over; it is not verified in unaided play or against the installed game. Issue #171 stays open.

## Next

Find what starts the opening section and what keeps the dragon in the rail camera's view in the later phases
(compare with footage of the installed game); draw the vehicle and Riku; play the ride without the break aid.

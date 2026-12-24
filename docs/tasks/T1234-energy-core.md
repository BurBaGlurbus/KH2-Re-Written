# T1234: Space Paranoids' energy core (TR01_MS101) plays through with a tour aid that tries each core in turn

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1234 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1233 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 08f8960b |

## Problem

TR01_MS101 (step 414) clears on 130 before its timer runs out (kind 4:
120, 120, 10). Gauge 0 has first 0, max 30 and warning 25.

From the scripts:

- **The cores.** The room places twenty F_TR020 cores (objentry 762,
  spawn arg 1..20) and F_TR170 at the centre. The first core to start
  draws the right core's number, `0:16(20) + 1`, into the shared record's
  +4.
- **Flash.** All cores play 'flash' (state 1: hits do nothing), and the
  right one is lit. When Sora comes within 500 of the right one, or 900
  ticks pass, the cores 'shuffle' and then 'move' around the ring
  (state 0).
- **A hit during the move.** On a hit whose reaction is 6..11 (2:64,
  trigger 6):
  - On the right core, the act 'hit' raises 130.
  - On another core, the first hit since the last flash or stop scatters
    four PRIZE_TR (1:278) and sets the shared +12, which makes the cores
    flash again.
- **Freeze.** Each prize taken adds one to gauge 0 (FUN_1403fb3a0). At 30,
  GAUGEMAX (137) turns on F_TR170's collision 0 (1:52), and that offers
  Freeze (466). Freeze captures Sora (slots 252 and 253, the TR03
  pattern). Its pulse 1 plays F_TR170's 'stop', which shouts 'stop' to the
  cores: state 2 for 1800 ticks. During the stop each wrong core still
  gives its four prizes, and the right one still clears.

No engine code was missing. The unattended tours had no way to strike the
cores: the plain step tour does not attack, and the combat tour locks onto
the nearest actor, which is F_TR170 at the centre.

## Change

Tour aid `KH2RW_TOUR_KEEP_CYCLE=<model>:<ticks>` (`enemy_battle_tour.rs`
`keep_near`). With `KH2RW_TOUR_KEEP=<distance>`, Sora is kept by the live
actors of that model in turn, the next one every that many ticks, instead
of by the nearest script actor. He tries each core in turn, as a player
who lost track of the lit one would.

## Steps

1. Disassembled F_TR020 and F_TR170. Read their act tables (flash 4169,
   shuffle 4404, move 3860, stop 4686, hit 4774, break 4914, dead 5084)
   and the TR01_MS101 mission record (gauge and timer).
2. Ran step 414 under the combat tour, area mode:

       KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=7600 KH2RW_TOUR_KEEP=90 KH2RW_TOUR_KEEP_CYCLE=F_TR020:30 KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_TAP_ATTACK=12 ... --enemy-combat-tour, step 414, 7600 frames

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/r414b`..`r414f`.

- r414b/c/d: no prizes and no 130. In r414b Sora never attacks. In
  r414c/d the combat tour strikes one core or none, and stops at 1800.
- r414e (a 60-tick cycle):
  - Prizes come from wrong hits during the moves; gauge 30 at 6414.
  - Freeze is offered on F_TR170 at 6415 and taken. The cores stop at 6537.
  - Five wrong cores give prizes during the stop; the timer ran out first.
- r414f (a 30-tick cycle):
  - GAUGEMAX at 4607, Freeze at 4610 (captures 252, then 253 at 4738 with
    the let-go fall).
  - The cores stop at 4727.
  - 130 at 4956, then mission end code 7 and story flag `tr01_ms101`.
  - The area verdict reports no faults for F_TR020 or F_TR170.

## Checks

- `cargo clippy -p main --all-targets --locked -- -D warnings` in a clean
  worktree of 08f8960b plus this change: PASS.
- `rustfmt --check` on the changed file: PASS.
- `cargo test`: NOT RUN (no test covers the tour aids).

## Uncertainty

- The run uses tour aids: Sora is kept by each core in turn, prizes are
  picked up and Attack is pressed on a timer. A player's own play is
  untested.
- A second 130 is logged at the run's last tick (7599), long after the
  mission ended. Not traced.
- The lit core's look (1:125 on the right core during the flash) was not
  checked on screen.

## Verdict

PASS for the test run with aids. P11 is not advanced.

## Next

Space Paranoids' scripted missions are done (TR00 in T1232, TR01, TR03 in
T1233). Its Light Cycle stays parked. Next are the other worlds' skipped
missions, starting with Hollow Bastion's.

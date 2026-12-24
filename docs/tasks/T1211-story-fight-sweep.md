# T1211: fight-skip tour aids and a sweep of every story fight step after Day 5

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1211 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1208, T1209, T1210 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 9aef320d |

## Problem

The unattended player doesn't win most of the story's fights. Without
winning them, the story steps after each fight could not be checked in the
field. The coordinator's brief allowed test aids to get past these fights,
provided each fight skipped that way is named.

## Change (tour aids only; no game rule changed)

- `area_enemies::tick`: `KH2RW_TOUR_DEFEAT=<tick>[:<every>]`.
  - Sora takes no damage (F3's Invincible).
  - From that tick, every `every` ticks (default 60), each placed enemy
    still standing (objentry types 3, 4 and 0x15) is defeated, as F3's
    "Defeat this enemy" does. Its own dead act runs, so the unit counts and
    the mission see it go down.
  - A boss (class flag BOSS) drops to 1 HP instead, as `KH2RW_TOUR_LOW`
    does. A boss's mission learns of its death from the boss's own damage
    path, so Sora's next blow must land.
- `boss::mission_tick`: `KH2RW_TOUR_MISSION_END=<tick>:<code>`. Once, at
  or after that tick, the running mission ends with that code (7 complete,
  0x10 boss down) through `end_mission`, as the mission script's call
  would.

## Sweep

The script is `%USERPROFILE%\kh2-story-flags-out\msweep.py`. For every
step of the story walk (`census13.txt`, lines 100 to 850) that waits on a
mission end (signal 0x7 or 0x10), it:

1. warps to that step (`KH2RW_STORY_STEP`);
2. runs 1500 frames with `KH2RW_TOUR_DEFEAT=200:30`;
3. checks that the story's entry for the signal runs (`story_signal`: flag,
   event, jump).

Steps that failed were run again with
`KH2RW_TOUR_MISSION_END=400:<code>`. The results are in `msweep.txt` and
`msweep_force.txt`, and the runs in `runs\m*` and `runs\f*`.

| Result | Steps |
| --- | --- |
| Moved on with defeated enemies only (the mission's own end) | 57 of 118 |
| Moved on only with the mission end forced | 58 |
| Not moved on | 3 |

These are the 58 fights skipped by forcing the mission end. None of them
was won in the field:

- Beast's Castle: BB08_GIMMICK, BB11_MS102, BB12_GIMMICK, BB03_MS103,
  BB05_MS104A
- Olympus Coliseum: HE07_MS103, HE00_MS104A, HE00_MS104B, HE17_MS105,
  HE18_MS108, HE19_MS205
- Land of Dragons: MU01_MS102, MU02_MS103A, MU01_MS103C, MU07_MS106,
  MU08_MS204
- Disney Castle: DC02_MS100, DC00_MS101
- Port Royal: CA09_MS104, CA03_MS106, CA18_MS202
- 100 Acre Wood: PO06_MS101, PO07_MS201, PO08_MS301
- Space Paranoids: A_SCT_GIMMICK, TR01_MS101, TR02_MS102B, TR03_MS103,
  TR04_MS104, TR02_MS102_FREE, TR09_MS204, TR09_MS205
- Hollow Bastion: HB04_MS403, HB16_MS404B, HB16_MS404C, HB17_MS405,
  HB24_CONFINE, HB24_CONFINE_2, HB22_FM_SWITCH, HB01_MS601, HB33_FM_LEX
- Agrabah: AL09_GIMMICK, AL13_TRAP, AL13_TRAP_FREE, AL03_MS103
- Pride Lands: LK02_MS102, LK14_MS103
- Halloween Town: NM10_MS201, NM00_MS202, NM10_MS203, NM07_MS204
- The World That Never Was: EH14_MS103, EH15_MS104, EH19_MS105,
  EH24_MS110, EH22_MS111, EH23_MS112, EH20_MS113

These are the 3 not moved on:

- TT10_WORK_TIMBER (Day 5): a job object's command, not a fight. T1208
  passed it with the command pressed (`KH2RW_RC_PRESS`).
- TT12_WORK_BOX (Day 5): the job's gauge stays at 100. The run's Sora
  fights the room's test enemy and never hits F_TT110. Not a fight. Whether
  Day 5 needs every job is not traced; T1208 has the open item.
- hb21, line 495 (FM_MAP1_ROCK_OFF, signal 7 with no mission): something
  in the Cavern of Remembrance raises 7. It was not found, so the forced
  mission end has nothing to end. Final Mix content.

What the sweep found about the fights themselves (not fixed here):

- Many of the forced steps are bosses. The run's Sora hits the room's test
  enemy, not the boss.
- Others are gimmick or gauge missions: Beast's Castle's, Olympus'
  training, Land of Dragons' morale gauge, Disney Castle's escort, Agrabah's
  traps.
- The Beast's Castle ballroom (BB03_MS103) places no boss model, only F_EX000
  objects that have no object script, and Beast.

## Checks

| Check | Result |
| --- | --- |
| cargo build (release, main) | PASS |
| cargo clippy `-p main --no-deps -D warnings`; rustfmt on the changed files | PASS |
| Story entries run after each of the 118 mission and boss steps | PASS for 115 at unattended-run level (57 by their own end, 58 forced); 3 open, listed above |
| The fights themselves | NOT RUN for the 58 forced; the 57 pass only with the defeat aid |
| A person playing through any later world | NOT RUN |
| Unit tests | NOT RUN (none cover this; the suite is kept small) |

## Uncertainty

- Each step is checked alone, from the walk's progress at that step. The
  walk's own progress (`story_chain::walk`) is what the F3 Story chain page
  loads, not progress built by playing from New Game. A step could still
  need a flag or item that only real play gives.
- A forced end tells nothing about whether the fight can be won. It only
  shows that what follows the fight works.
- Cross-world jumps stop unattended runs (by design). Each step's run ends
  at its first cutscene or world change.

## Verdict

PASS at unattended-run level for the story flow after 115 of 118 fight
steps. The fights are not proven: 58 were skipped. Whole-game play by a
person: NOT RUN.

## Next

- The bosses the run's Sora doesn't hit (aim the autoplay at the boss).
- The BB03 ballroom boss's placement.
- The gimmick and gauge missions.
- hb21's signal 7.

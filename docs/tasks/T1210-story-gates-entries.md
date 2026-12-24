# T1210: story gates play their area entry's event and flag; terminals, Ansem's computer and Port Royal's helm checked

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1210 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1208 (field gates and talk points), T1209 (START_1) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 03a653d3 |

## Problem

1. Gates skipped the story. A gate is a reaction command that raises a
   signal: the Pit Cell's core (264, signal 9), Hollow Bastion's Approach
   (157, signal 9), or a world screen's answer such as Space Paranoids'
   terminal giving 0x3c. When one was taken, `room_simulate` jumped
   straight to the entry's place (`signal_jump`). It never ran the entry
   itself, so its event and its flag were skipped. Three examples:
   - The Pit Cell went to TR01_MS101 without event 105 or 105_END (0x4405).
   - The Borough went to entrance 51 without event 202 or 202_END (0x100b).
   - Space Paranoids' terminal went back to Ansem's Study without event 107
     or 107_END (0x4407).

   In the executable, FUN_1403aabe0 runs the area's entry for the signal.
   The story walk (`story_census`) does the same. Its census shows these
   events and flags on those steps.
2. A talk's choice row raised its signal only to the mission. Op 3 already
   opened a world screen for a world screen's signal (FUN_1402e4570). The
   choice row did not, although both go through FUN_1403aabe0.
3. The unattended runs could not reach the world screens' rows. Two tour
   aids were missing:
   - one to press keys on the screen itself;
   - one to press Triangle at a gate on a pedestal without moving Sora onto
     it (the latter landed in T1209).

## Change

- `room_simulate::field_after_step`: in story mode (`story_events::enabled`),
  when the area has an entry for a gate's signal or a world screen's
  answer, the signal goes to `story_signals`. `story_events::tick` then runs
  the entry: event, flag, then the jump. Outside story mode, and for
  signals the area has no entry for, the old jump stays.
- `field_npcs`: a chosen talk row whose signal opens a world screen opens
  it, as op 3 does.
- `world_menu_room`: `KH2RW_TOUR_WORLD_MENU_KEYS=<frame>:<bits>,...` [tour
  aid]. It presses on the screen's own frames (0 when it opens), as both
  press and repeat, so Left and Right move the Yes/No cursor.

## Findings (no change needed)

- The Yes/No under Ansem's Study's (`hb_co`) and Space Paranoids'
  (`tr_tm`) rows starts on No (`confirm` default 1). Left, then Decide,
  says Yes. An earlier run that pressed Decide twice had looked like a
  screen that never closed.
- Port Royal's helm is not a gate. It is the sailor (object 2312) on the
  ca03 deck, in event program 21's set `a00m`. His talk (752) shows a line,
  then op 3 raises 0x76, which opens the ship screen (`ca_na`). This was
  already ported. T1208 had found no source for it because it looked for
  objects only.
- A cross-world jump in an unattended run (Ansem's Study to Space Paranoids,
  and back) writes the hand-over and stops the run. That is by design
  (`jump_to_field`). A person's run starts the next world.

## Evidence (private, outside the checkout)

`%USERPROFILE%\kh2-story-flags-out\runs\` (step numbers are 0-based
`KH2RW_STORY_STEP`, the census line minus one):

- `pit413f`: tr01, Access Computer → `story_signal` 9, flag 105_END, event
  `tr:1:105`, jump to TR01_MS101.
- `h398b`: hb10, Approach → `story_signal` 9, flag 202_END, event
  `hb:10:202`, jump to entrance 51.
- `hb388h`: hb05, Access Computer (194) → `hb_co` → the first row, Left, Yes →
  answer 0x3c → jump to tr00 entrance 50 (the run stops at the world
  change).
- `tr415c`: tr00, the terminal (246) → `tr_tm` → Yes → answer 0x3c →
  `story_signal`, flag 107_END, event `tr:0:107`, jump to hb05 entrance 50.
- `ca337c`: ca03, talk to the sailor → `ca_na` → Yes → answer 0x3c → jump
  to ca21. SHIP_BATTLE starts.
- `step.sh` and `stepk.sh` are the run scripts.

## Checks

| Check | Result |
| --- | --- |
| cargo build (release, main) | PASS |
| cargo clippy `-p main --no-deps -D warnings` | PASS |
| rustfmt on the changed files | PASS |
| The Pit Cell's and the Borough's gates play their event and set their flag (unattended) | PASS |
| Ansem's computer → Space Paranoids; Space Paranoids' terminal → Ansem's Study with event 107 (unattended) | PASS |
| Port Royal's helm → the ship battle (unattended) | PASS |
| The talk-choice change on a choice row that raises a world screen's signal | NOT RUN (no such row met in this pass) |
| Events started in a person's session after a gate (unattended runs log `started: false`) | NOT RUN |
| Unit tests | NOT RUN (none cover this; the suite is kept small) |

## Uncertainty

- [I] The mission sees a gate's signal first in the executable
  (FUN_1403aabe0 → mission, then entries). Here a gate's signal still
  does not go to the mission's signal list. That is unchanged from before,
  and none of the checked steps has a mission waiting on one.
- The walk's terminal side trips (census lines 389 to 394: Ansem's Study to
  Space Paranoids areas with programs 0) are the walk exploring each
  screen answer. They are not story steps.

## Verdict

PASS at unattended-run level for the five steps above. A person playing
through Hollow Bastion, Space Paranoids and Port Royal: NOT RUN.

## Next

Continue the walk's later worlds. Day 5's fights and the mission ends are
still not won by autoplay.

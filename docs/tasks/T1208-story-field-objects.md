# T1208: story mode runs the field's job objects, examine points and signal-raising people; new rooms keep their objects

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1208 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1202 (story chain page), T1204, T1207 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after f27b8942 |

## Problem

The story pass after Twilight Town Day 5 found five things in the field
that stopped a story step:

1. Day 5's jobs are object scripts. For example, TT10_WORK_TIMBER is
   finished by F_TT170, objentry type 8: its trigger 11 takes reaction
   command 613 and raises 82 (MISSION_1), which ends the mission, and the
   area's entry 7 (MISTERY_B_END) moves the story on. Field gimmicks
   (types 8, 13, 23) only ran with `KH2RW_FIELD_GIMMICKS`, so the job
   object was never made.
2. A REACTION shape whose argument is 0x83 offers the spawn record's
   command (+0x2c). Script objects placed from spawn records left it out.
3. The gallery clears its actors when it sees the room change
   (`enemy_gallery::service`). When `area_enemies::tick` placed a new
   room's objects before `service` had seen the change in the same frame,
   the clear removed them as they were made. The two systems have no fixed
   order, so a room came up empty only some of the time. This was seen on
   the story-step warp. Ordinary room changes use the same path.
4. A type-8 object whose command is Examine (execute 0x1e) runs its
   placement's talk script (FUN_1403a8b10 → FUN_140400cd0). The field only
   made a gate of it when the script raised one signal the area jumps on.
   A script with choice rows was dropped. In the Old Mansion library
   (tt27, story step 170), "Read The Book" (639) asks which book. Its rows
   raise 0xa, 0xb, 0xc and 0x33, so nothing offered the 0xa the story
   waits on.
5. Some townspeople (type 15) offer a command that raises a signal
   directly (execute 0x7f): N_HB010's "Approach" (157) raises 9 in Hollow
   Bastion's Borough (step 178). Only shop signals were handled for
   townspeople. The same applies at Beast's Castle (steps 211, 217), Hollow
   Bastion (223, 229, 390) and Port Royal (399).

## Change

- `enemy_battle::field_gimmick`: in story mode every field gimmick runs.
  The exceptions are the ones another system makes: the skateboards
  (F_TT010*), the light cycles (F_TR140) and the Hundred Acre Wood games'
  props (F_PO*). `KH2RW_FIELD_GIMMICKS` still chooses them when it is set.
  The sandbox is unchanged.
- `enemy_catalog`: the catalog is built when a room loads, before a story
  step or the F3 Story chain page turns story mode on, so it now lists
  those gimmicks whatever the mode (`enemy_battle::story_gimmick_name`).
  Whether one is made is still decided when it is placed. F3's enemy lists
  show these objects too.
- `enemy_script::Carried::command` holds the spawn record's +0x2c, and
  `reaction_command::inputs` passes it to `rc::shape_command`.
- `area_enemies::tick` places a room's objects only once the gallery has
  seen that room (`EnemyGallery::observed`).
- `AreaSource::gates` returns talk points (`area::TalkPoint`) beside the
  gates: an Examine/Talk object whose script raises no signal the area
  answers. The room loads their scripts. `field_npcs` offers the nearest
  one whose REACTION shape holds Sora, by the same rule as a townsperson.
  The talk window runs its script, so its choice rows raise their
  signals. [U] Such an object has no TARGET shape, so the talk camera uses
  its REACTION shape.
- `gates` also makes a gate of a townsperson whose command is execute 0x7f
  with a signal that is not a shop's. [I] The gate stays at the spawn
  point.
- Test aids:
  - `KH2RW_STORY_STEP` waits for tick 30.
  - `KH2RW_TOUR_SORA_AT=<tick>:<x>:<y>:<z>[:<hold>:<yaw>]` (field frame):
    Sora stands there, facing `yaw`, for `hold` ticks.
  - `KH2RW_RC_PRESS=<tick>,...` takes an object's command in an unattended run.
  - `story_arrival` logs the area's points, the entries waiting on
    signals, what the room's talks can raise (`talk_signals`, from op 3
    and the choice rows, `visual::dialogue::message_choices`), the gates'
    signals and the talk points.
  - The `KH2RW_FIELD_GIMMICKS` trace shows each gimmick's command shapes.
  - `story_census` gains `--dump-file` and `--dump-scripts`.

## Evidence (private, outside the checkout)

`%USERPROFILE%\kh2-story-flags-out\`:

- `runs\d100h*`: story step 100 at tt10 p120. F_TT170 offered 613; the
  press raised 31 (613), then 82, then the mission's end, then story signal
  7 (flag 0x86f MISTERY_B_END).
- `sweep.txt` and `sweep_g.txt`: the story walk's steps 99-314, before
  and with story-mode gimmicks.
- `scripts\`, `gh\`: the object scripts and the exe reads.
- `talkcheck.txt`, `talkcheck2.txt`, `talkcheck3.txt`: every walk step from
  99 on that waits for a talk or board signal (9 to 0xc, 0x3c to 0x41),
  and whether the room offers it: by a talk, a gate or a zone (kind 3).
  The three files are before the fixes, with talk points, and with the
  townspeople's gates.
- `runs\jb7`: the job board. `runs\p170g`: the Mansion book's choice.
  `runs\h178`: Hollow Bastion's Approach.

## Checks

| Check | Result |
| --- | --- |
| cargo build (release) | PASS |
| Day 5 wood-pile job ends and the story moves on (unattended) | PASS |
| Day 5 job board: Investigate (387) on F_EX000 raises 0xa and the story goes to tt36, event 523 (unattended, `runs\jb7`) | PASS |
| Day 5 figure job (tt36): mission starts, its fighters spawn in waves and fall (DEAD_ENEMY) | PASS (run `fig1`) |
| Steps 99-314 with story-mode gimmicks: no panic, every step ends (`sweep_g.txt`) | PASS. Steps 213 (bb04) and 246 (tr01) log Bevy's `slab_allocator` "use-after-free" error lines, but keep running |
| Mansion library: Read The Book, row 1 raises 0xa; the area jumps to program 206 and event 812a starts (`runs\p170g`) | PASS |
| Hollow Bastion Borough: Approach (157) on N_HB010 raises 9 and jumps to entrance 51 (`runs\h178`) | PASS |
| Talk or board signal steps whose room offers no source after the fixes | 1 left: step 245, tr01 Pit Cell, signal 9 (Tron's talk is text only) |
| Terminal steps (0x3c to 0x3f) in Space Paranoids, Hollow Bastion and Port Royal | NOT RUN: their gates open the world screens (0x57, 0x58), whose answers are T1147's; the unattended run opens tr_tm but does not choose a row |
| cargo clippy (main with `--no-deps`; visual, area), rustfmt on the changed files | PASS |
| Day 5's figure, mirror and box jobs played to their end | NOT RUN (unattended play does not win them; see Uncertainty) |
| Unit tests | NOT RUN (none cover these systems) |

## Uncertainty

- The field gimmicks had been off while each type was checked. In story
  mode they now all run, checked or not. The re-sweep shows only that none
  of them crashes a room on arrival, not that each one behaves.
- Which of the Day 5 jobs the original requires before Day 6 was not
  traced. The story walk takes all four.
- The figure and mirror jobs' mission scripts complete on signal 2, which
  FUN_1403fed40 raises when the area's last counted enemy goes down
  (`area_enemies::units_tick`, already ported). The box job completes on
  0x88, a gauge running out (FUN_1403fa310, already ported). Neither was
  reached unattended: the autoplay does not beat the jobs' fighters.
- Steps 343, 353, 354, 365 and 374 (Port Royal, 0x3c to 0x3f) show no
  gate. Their rooms have one talk (118) and no world screen. Not traced.
- The job board's gate raises its talk's first signal at once (`gates`,
  T1040). The original shows the board's talk first (FUN_1403a8b10 case
  0x1e). The story moves on the same way, but the text is not shown.

## Verdict

PASS at run level for the wood-pile job, the job board, the Mansion book
and the Borough. The story chain is not proven past these steps: the Day 5
fights, the terminals and step 245 are open.

## Next

Step 245 (Pit Cell's 9), the Port Royal 0x3c steps, then the walk's
mission ends world by world.

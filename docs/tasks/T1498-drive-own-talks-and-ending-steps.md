# T1498: [Test aid] The story drive waits only for its own talks, asks for a command longer, and passes the ending's unearned movies (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1498 |
| **Gate** | P11 story progression (#221, items 1 and 3) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1496, T1497 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 to T1497 and this change (test builds `binT`, `binF`) |

## Question

The unbroken run on the T1497 build stopped at step 44 of 1239 with the drive "stuck". The run on
the build before it had passed that step. What did T1497 break, and what else did its first long
run show?

## Findings

1. **A window the room opens by itself held the drive.** T1497 had the drive wait while any talk
   window was open. The room before step 44 opens a small window on its own at its start. The drive
   waited for it (up to its limit of a minute); meanwhile the unattended run walked Sora out a door
   into the next room, from where step 44's room is one door away, so the drive took the door. Step
   44 is an arrival event of programs that only a jump asks for; a door loads the room with the
   table's programs, the event never came, and the run ended.
2. **A reaction command is refused while Sora is in his battle stance.** Step 11's command ("Pick
   It Up" in a running mission) was refused for some seconds after the unattended run's last blow.
   One stand-in period (five seconds) was sometimes too short: it worked in run `tk1` and fell back
   to the raise stand-in in the long run.
3. **The ending was played twice in a chain test.** The walk has steps for the two secret movies
   (977, 979) whose flags are set only when the movies were earned. With the clear loaded, the
   drive took them as still to do and went back to the ending's world. T1466's shortcut did the
   same.

## Change

All of it is the test aid's (`story_drive.rs`).

- The drive waits for a talk only when it asked for it (a wanted signal is set); the command it
  was asking for is dropped when the talk opens, and the wanted signal is cleared at each new
  action.
- A command is asked for two stand-in periods, and the drive takes no other action while it asks.
- An arrival step whose room runs other programs than the step's, where the step's programs are
  named by a jump, is loaded with those programs (logged as `warp`, a stand-in).
- With both clear flags in the save, steps of the ending's world are not gone back to.

## Steps and evidence

Chain runs on build `binT` (this change with T1499's diagnostic still in). Logs are private, outside
the checkout.

- `tk2` from step 10: step 11 by the command (asked at tick 578, the event started at 713), 13 by
  lock-on, 16 by the door, 17 by the gate; 14, 18, 19, 27 by stand-ins as before. Ran on to step 27
  until its time limit.
- `tk3` from step 40: step 44 warped at the first stand-in period as before T1497, its event
  played, and the run went on to step 63 until its time limit.

## Checks

| Check | Verdict |
| --- | --- |
| Step 11's command taken after a refusal period | PASS (`tk2`) |
| Step 44 passed with the room's own window open | PASS (`tk3`) |
| An arrival entered by a door loaded with its programs | NOT RUN (the door is no longer taken at step 44; no other case was staged) |
| The ending's world not gone back to after the title load | NOT RUN here (the unbroken run's record) |
| `rustfmt --check` on `story_drive.rs` | PASS |
| `cargo clippy` | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- How long the battle stance refuses a command was not traced; two periods is from the runs.
- Finding 1's hazard is older than T1497: the unattended run can walk out a door before any
  stand-in period. The third change covers arrivals; other steps reached that way are not covered.

## Verdict

PASS (test aid) at the level of runs `tk2` and `tk3`; two checks NOT RUN.

## Next

T1499; the unbroken run's record.

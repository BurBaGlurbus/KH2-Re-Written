# T1514: Test aid: the room-to-room walk holds the unattended stick (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1514 |
| **Gate** | P11 story progression (#221, item 2: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1512 |
| **Build/source identity** | KH2RW from local main at 2487d4bb plus this change (test build `binF2`); no exe reading in this task |

## Fault

In the unbroken run `ung18` (T1512's build) two of the eight steps walked room by room went to
and fro for eight rooms and were then warped: step 163 (tt07 to tt08 by tt06) and step 222
(bb07 to bb08 by bb00). The drive's exit was right each time. In the room on the way the
unattended stick's wandering took Sora out another exit before the drive's next period, back
toward where he came from.

## Change

`story_drive.rs`, test aid only:

- While Sora is being walked to a step's room (`on_the_way`), the unattended stick is held
  centred in the rooms between, as it already is in the step's own room.
- In a room on the way the drive walks on after a fifth of its usual first wait, once; its
  later periods there are the usual ones, so the walk into the exit is not cut short by the
  next period (the first form of this change warped 60 ticks after the exit).

## Steps and evidence

Logs are private, outside the checkout. Chain runs with the test room's Shadow kept out:

| Run | From step | Result |
| --- | --- | --- |
| `sz1`, `sz2` | 162, 221 | first form: step 236 walked 4 rooms; 191 and 234 warped 60 ticks after their exit |
| `ta1` | 189 | step 199 walked 2 rooms; 191's exit did not take Sora out, warped a period later |
| `ta2` | 232 | step 236 walked 4 rooms (about 145 ticks a room); 234's exit did not take him out, warped a period later |

## Checks

| Check | Verdict |
| --- | --- |
| A walk of several rooms arrives without going to and fro | PASS (steps 199 and 236) |
| An exit that does not take Sora out ends in the warp, not a loop | PASS (steps 191 and 234) |
| Steps 163 and 222 themselves | NOT RUN (the short runs started in their rooms) |
| The whole walk on this change | NOT RUN (run `ung20` started on it) |
| `rustfmt --check` on the file | PASS |
| `cargo clippy -p main` | PASS for this file (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |

## Uncertainty

- Why the exits of steps 191 and 234 did not take Sora out was not looked into (the place the
  drive stands him at, or an exit shut from that side).
- Run `ung19` is on T1512 without this change: its warps count will be higher than `ung20`'s.

## Verdict

PASS at the level of the short runs; the whole walk on it is NOT RUN.

## Next

The warps left when `ung20` ends.

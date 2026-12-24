# T1505: [Test aid] A step without a flag counts as taken when its signal is answered (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1505 |
| **Gate** | P11 story progression (#221, item 1: one unbroken New Game run) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497, T1502, T1504 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 to T1504 and this change (test build `binI`) |

## Fault

The third unbroken run (`ung11`, the build with T1495 to T1499) went round in a circle at step 193,
the first of the three recaps at the computer in tt27. The drive asked for the same talk seventy
times in fourteen minutes: talk, recap event, back in the room, the same talk again.

## Cause

289 of the walk's steps wait for a signal and have no story flag (the recaps, the job board's
choices, the terminals' rows, the cup choices). Nothing in the save says such a step is done, so
the drive keeps its own list of them. Only its raise stand-in wrote to that list. Since T1497 a
talk or a gate can raise the signal from the game's side, and the step was never listed: when the
room came back, the drive found the same step again. A mistake of T1497; T1502's doors and T1504's
rows would have met it the same way.

## Change

- `story_events.rs`: when an entry of the room answers a signal, the drive is told
  (`story_drive::answered`).
- `story_drive.rs` (the test aid): it keeps which step without a flag it is working toward and the
  signal that step waits for; `answered` lists that step as taken when the signal matches, whoever
  raised it. The raise stand-in's own listing stays and no longer lists a step twice.

## Steps and evidence

Chain run `tk4` from step 190. Logs are private, outside the checkout.

- Steps 193, 195 and 197 (the three recaps) were each asked for once by talk and played; the run
  went on through tt28 and into Beast's Castle, to step 214 at its time limit.

## Checks

| Check | Verdict |
| --- | --- |
| The three recaps each played once, the walk goes on | PASS (`tk4`) |
| The other steps without a flag | NOT RUN (the unbroken run started on this build) |
| `rustfmt --check` on the two files | PASS |
| `cargo clippy` after this change | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- A step is listed when the room answers its signal. If the same signal is answered for another
  reason while the step waits, the step is skipped; none is known.

## Verdict

PASS (test aid) at the level of run `tk4`.

## Next

The unbroken run on this build (`ung13`), and its record.

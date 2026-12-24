# T1502: [Test aid] The story drive walks through the door a step's signal belongs to (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1502 |
| **Gate** | P11 story progression (#221, item 3: fewer stand-ins) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497, T1498 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 to T1499 and this change (test build `binG`) |

## Question

T1497's census left 70 raise stand-ins with no sender found among the room's talks, gates and
points. About half of them raise signal 1. What sends signal 1?

## Finding

A door. Going through a door raises signal 1 with the door's point number before the door's own
jump (`story_events.rs`, from the exe's door routine), and a story entry that answers takes the
jump over. The walk's steps of this kind carry the door's point number as the signal's argument.
In the run stopped at step 688, 33 of the 70 unexplained raises are signal 1.

## Change

`story_drive.rs` (the test aid): for a step that waits for signal 1 with a point number, the drive
looks for that door in the room and has Sora walk through it, the way it already goes to another
room (logged as `exit` with `door: true`). The raise stand-in stays as the fallback.

## Steps and evidence

Chain run `dr1` from step 136. Logs are private, outside the checkout.

- Step 137 (signal 1 of door 58): Sora was put before the door at tick 582 and walked in; the
  door's signal came at tick 599, the entry's event started. Played.
- The run went on through steps 138 to 147 (two more ordinary doors, two warps) to its time limit.

## Checks

| Check | Verdict |
| --- | --- |
| A door-signal step played by walking through the door | PASS (step 137) |
| The other 32 such steps | NOT RUN (the next unbroken run) |
| `rustfmt --check` on `story_drive.rs` | PASS |
| `cargo clippy` | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- The unbroken run that was going while this was written is on the build before this change, so its
  counts do not include it.
- What is left of the 70: signals 0x3c to 0x41 (18 steps; the job board's choices among them),
  0xa1 (6), 0x2f (4), 0x7 (3), 0x2e (2) and four single ones. Their senders are not found yet.

## Verdict

PASS (test aid) at the level of run `dr1`.

## Next

The unbroken run's record; the job board's choices.

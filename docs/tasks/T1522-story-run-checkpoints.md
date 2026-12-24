# T1522: Test aid: checkpoints of a story run, and going on from one (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1522 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1497, T1515, T1521 |
| **Build/source identity** | KH2RW from local main at e6aec24e plus T1521 and this change; no exe reading in this task |

## What it is

A story run that met a fault had to start again at New Game. A run now keeps checkpoints and
another run goes on from any of them.

## Change

Test aid only; nothing here runs without its variables.

- `story_checkpoint.rs` (new). `KH2RW_STORY_CHECKPOINTS=<folder>`: as the host starts a room on
  a hand-over image, what that room starts from is kept in a folder of its own,
  `s<step>-w<world>-a<area>`: the image (`save.sav`), the room's config, its options as command
  line arguments (`args.txt`) and the drive's own state (`state.json`). One is kept at each
  change of world and every 25 steps in the same one (`KH2RW_STORY_CHECKPOINT_EVERY`).
- `KH2RW_STORY_RESUME=<one of those folders>` with `room <root> <manifest> <config.json>
  --load-image <save.sav>` and the lines of `args.txt`: the run goes on from there.
- `story_drive.rs`: what the drive keeps from room to room (the step it does not go back
  before, the signals it has raised, the chests opened, the step Sora fell at) is given to the
  checkpoint and taken from it (`kept_state`, `restore`).
- `host.rs`: calls it when a room is about to load. `room_launch.rs`: before the first room of
  a resumed run is read, the story is switched on as it was in the run that kept it (New Game's
  or a chosen step's). The switch is in the process, not in the save: without it the first try
  came back to a room with every area open and no story event.

The parts of a run hand over to each other by the same image, so a room started from a
checkpoint starts as it did in the run that kept it. Not kept: the gift notices still to be
shown, which live in the process only.


## Checks

| Check | Result |
| --- | --- |
| A run (`resC`) started from `fastH`'s checkpoint at step 216 reaches step 246 | PASS, 231 s |
| Its 22 named events are the same, in the same order, as the run's own from there | PASS |
| Its saves at steps 241 and 242 against the run's own: story flags | PASS, 0 bytes differ |
| The rest of those saves | 14 bytes differ: checksum, munny, play time, kill counters, item counts; as between two runs of the same stretch |
| The party in every room | PASS, the same two members (after T1524) |
| Error lines | 0 |
| `rustfmt --check`, `cargo clippy` on the touched crates | PASS for the touched code |
| Test suite | NOT RUN (project rule) |

The first two tries found a fault each: the story switch (above), and the party of T1524, where
the resumed run was right and the run that kept the checkpoint was wrong.

Evidence: private run folders `fastD`, `resA`, `fastG`, `resB`, `fastH`, `resC`.

## Uncertainty

A checkpoint of the full run was resumed too (T1525). One of a game started by the title's New
Game row (the story switched on there) was not.

## Verdict

PASS for runs started at a story step. Next: T1523, then the run from step 971.

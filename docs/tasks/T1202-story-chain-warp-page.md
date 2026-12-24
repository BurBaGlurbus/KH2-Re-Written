# T1202: F3 Story chain page (jump to any story step)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1202 |
| **Gate** | P11 story progression (#189), stage 2 of the story port |
| **Owner** | Claude for burba |
| **Prerequisites** | T1201 (`area::story_chain`, the walk from New Game to the ending) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after dd270951 |

## What changed

- `source/main/src/area/story_walk.rs`: the T1201 walk over the installed
  areas. It reads each area's map/btl/evt script groups from
  `ard/{lang}/{code}{area}.ard` once (a cache of a few KB per area). It
  starts from a fresh copy of the room's own flag store
  (`Progress::fresh`: same tables, flags cleared, the world's start blocks
  laid) and walks at most 2000 steps.
- F3, Warp tab, Events: a new **Story chain** row opens the walk's parts. A
  part is a run of steps in one world; its row shows the step range. Each
  part opens its steps. A step row names the event it plays, or the flag
  it sets, and shows the room and how the walk got there (arrival, walk,
  raised signal, script flag, world map, landing flag). The step list can
  be searched by typing.
- Choosing a step replays the walk from New Game up to that step and puts
  the flag store it reaches into the room (story flags, world flags,
  programs). The room's story entries then run (`story_events::choose_story`,
  also in the sandbox). Sora is warped to the step's room and entrance with
  the step's map/btl/evt programs. When the step waits for a field signal
  (a "raised" step), the message says to send it from F3 > Mission signals.

## Steps run

1. `cargo check -p main --locked`
2. `cargo clippy -p main -p area --all-targets --locked`: no warnings in
   these files. Two warnings remain in `source/creator/src/area.rs`, which
   belongs to another thread's uncommitted work.
3. `rustfmt --edition 2024 --check` on the changed files
4. Release launcher build (`tools/Build-Launcher.ps1 -Skate3`)

## Evidence

- The walk itself is T1201's census (772 steps, 525 events). This page
  replays the same walk on the same data.
- Private notes are in the story-flags research folder (`survey.md`).
  Nothing from the game is in Git.

## Checks

| Check | Result |
| --- | --- |
| build, clippy, fmt for the changed files | PASS |
| opening the page and choosing a step in the game | NOT RUN |
| the event playing on arrival after a chosen step | NOT RUN |
| a chosen step's save written and loaded back | NOT RUN |

## Uncertainty

- Where the walk guessed a field signal (a raised step), the room waits
  for a signal the player's actions send in the original game. That
  sender is not ported for every signal (see T1201's list).
- Choosing a step replaces the room's flags but not Sora's level, items or
  party. Those stay as they were in the session.

## Verdict

PASS at build level. In-game use is NOT RUN.

## Next

Stage 3: missions started from story scripts (op 0x15) and their result
paths. Also the field senders for the signals the walk had to raise.

# T1524: Each room loads its own place's party members (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1524 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T328 (each world's party), T433 (one window for every part) |
| **Build/source identity** | KH2RW from local main at e6aec24e plus T1521 to T1523 and this change (and other threads' uncommitted work in the same checkout); no exe reading in this task |

## Fault

A place's members (`AreaSource::members`) were put in a value that can be set once per process.
T328 wrote it when each room was a process of its own. Since T433 one process hosts every room,
so the first room's members were every later room's: New Game begins with Roxas alone, and no
room after that loaded Donald, Goofy or a guest until the game was closed and started again.
It went the other way too: a room that should have Sora alone kept the first room's two.

The room logs show it: `"party":[]` at the start of all 555 rooms of the full story run
`ung16`, all 439 of `ung17` and all 230 of `fastG`. A run resumed from a checkpoint of the
latter in Beast's Castle (its first room in a new process) had Donald and Goofy.

## Change

`room_input.rs`, `room_load.rs`: the members are set at every room load, and cleared first, so a
room that is no field place takes the default ones.

## Checks

| Check | Result |
| --- | --- |
| Members at the start of each room, steps 200 to 716 (`fastH`) | PASS: two in 265 rooms, one in 2, none in 5 (before: none in all 230 of `fastG`) |
| A run resumed in Beast's Castle and the run it came from have the same members | PASS |
| Story events and flags to step 246 as without the change | PASS |
| Error lines | 0 |
| `rustfmt --check`, `cargo clippy -p main` | PASS for the touched code |
| Played by hand | NOT RUN |
| Test suite | NOT RUN (project rule) |

Evidence: private run folders `ung16`, `ung17`, `fastG`, `fastH`, `resC`.

## Uncertainty

- Which rooms should have one or no member was not compared with the game room by room.
- The full runs before this change showed the story with Sora alone. What the members do in its
  events and fights past step 716 is seen first in the next runs.

## Verdict

PASS at run level. Next: the run from step 971 to 1239 and the full run (#221).

# T1510: Test aid: the story drive walks round a talk or gate until its command is taken (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1510 |
| **Gate** | P11 story progression (#221, item 2: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497, T1508, T1509 |
| **Build/source identity** | KH2RW from local main at fe3b49c6 plus T1508, T1509 and this change (test build `binW`); no exe reading in this task |

## Fault

Of the 195 raise stand-ins of the whole walk, 30 followed a talk or gate the drive had asked for
by play and lost. T1508 and T1509 are the game's share. The rest were the drive's:

- It stood Sora at one place, on the side he came from. A command is dimmed from the wrong side
  and a dimmed press is refused (steps 192, 283, 364, 369).
- It put him on the highest floor under the place, which may be a roof, or on the sea bed under
  a talker who floats (401).
- Its press took any talk the room offered. The room offers one talk at a time, the nearest:
  beside the seated boy of step 192 lies a book, and the drive read the book.
- A window the room had opened by itself was up when it asked (236): no command is taken under
  one.
- It gave up the talk when any window opened, its own or not.

## Change

`story_drive.rs`, test aid only:

- The places by a talk or gate are 8 sides at two distances, on the floor under it and the one
  above; the first is the one nearest its height, Sora's own side first. Every 30 ticks without
  a take he moves to the next (18 places inside the two periods a command is asked for). A
  swimmer keeps the target's height.
- The press is for the talker the drive wants (by where the talker stands) and, in the field,
  for an actor's command at a gate (T1509).
- A window the room opened by itself is waited out for up to 8 periods before the talk or gate
  is asked for.
- A command refused in a battle is asked for once more after the enemies are down.
- A log line (`story_drive_talk_shape`, every 60 ticks while a talk is asked for): what the
  search is given.

`reaction_command.rs`: the drive's hooks (take, refuse, the talker's place, the log).

`area.rs`, `field_npcs.rs`: the room picks a talk point by the same shape the search offers it
by (the entry's offset was left out of the room's test). No point of the walk showed a
difference; the two tests now cannot disagree.

## Steps and evidence

Logs are private, outside the checkout. Chain runs on `binW` (the last build before a clippy
fix of three lines), the test room's Shadow kept out:

| Run | From step | Steps now played |
| --- | --- | --- |
| `sn1` | 190 | 192 (Talk, on the 9th place), 193, 195 |
| `sn2` | 234 | 236 (Approach, after the room's own talk) |
| `sd3` (`binN`) | 281 | 283 (Go To The Rescue, on the 6th place) |
| `sg3` (`binR`) | 362 | 364, 365, 366, 369 |
| `sm2` | 400 | 401 |
| `sn3` | 892 | 894, 895, 896 |
| `sm1` | 1028 | 1029 |

Still lost: step 573 (100 Acre Wood, a gate 400 above the floor; other commands are offered
there, the gate's never).

## Checks

| Check | Verdict |
| --- | --- |
| The steps of the table go by play | PASS (the runs named) |
| Step 573 | FAIL (stand-in as before) |
| The other lost steps (11, 374, 387, 536, 589, 600, 606, 613, 882, 909, 910, 912, 993, 1115, 1122, 1127, 1132, 1141; world screens of 271, 300, 304) | NOT RUN |
| The whole walk on this change | NOT RUN (the unbroken runs `ung14`, `ung15` are on builds before it) |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |

## Uncertainty

- A step now costs up to 18 moves of Sora before the stand-in; a place on another floor may put
  him where a zone or a fall waits. None was seen in the runs above.
- The build after the clippy fix was not run again at these steps.

## Verdict

PASS at the level of the runs named; step 573 open.

## Next

An unbroken New Game run on this build, and its record with the counts.

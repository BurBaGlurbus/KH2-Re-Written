# T1506: A gate's signal and a world screen's answer are raised with argument 0, as the exe does (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1506 |
| **Gate** | P11 story progression (#221, item 1: one unbroken New Game run) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497 (the drive takes gates by play), T1505 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); the exe read with plain headless Ghidra (private, outside the checkout); KH2RW from local main at e1d714f5 plus this change (test build `binJ`) |

## Fault

The fifth unbroken run (`ung13`) reached step 896 of 1239 and ended there with code 1 after 9400
ticks. Space Paranoids, the I/O Tower's hallway (tr10): the drive took the gate by play, the room
left for the fight's programs, the drive warped back, took the gate again, eight times.

## Cause

A fault of the game, not of the test aid. It showed only now because the drive's stand-in had
always raised this signal itself, with argument 0.

- tr10's programs hold two entries for the gate's signal: the first has no flag and jumps to the
  fight's programs; the second plays event 207, sets 207_END and jumps on.
- The exe's entry search takes an entry whose argument equals the raised one at once, and
  otherwise the last entry of that signal. [O, traced before]
- The exe raises a gate's signal with argument 0 (the reaction's dispatcher) and a world screen's
  answer with argument 0 (the screen's close). [O, read here] Both entries have argument -1, so
  the exe takes the last: event 207.
- The rewrite raised both with argument -1, which equals the first entry's argument: the first
  entry answered. A player at this gate got the fight's programs with no event and no flag.

## Change

`room_simulate.rs`: the gate's signal and the world screen's answer go to the area's entries with
argument 0. One line of behaviour, with the exe's routines named in the comment.

## Steps and evidence

Logs are private, outside the checkout.

- `ung13`, the last room: the gate's signal answered by the entry without a flag, eight times.
- Chain run `tail1` from step 893 on the fixed build: the gate's signal was answered by 207_END
  with event 207, and the run went on past step 904.

## Checks

| Check | Verdict |
| --- | --- |
| tr10's gate plays event 207 and sets its flag | PASS (`tail1`) |
| Every other gate and screen answer of the walk with the new argument | NOT RUN here (the unbroken run `ung14` on this build; the stand-in had used argument 0 for all of them in earlier staged runs) |
| The two exe call sites' argument | PASS (decompiled) |
| `rustfmt --check` on the file | PASS |
| `cargo clippy` after this change | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |
| The gate watched in the installed game | NOT RUN |

## Uncertainty

- Rooms with two entries for one gate signal other than tr10 were not listed. In each of them the
  entry that answers has changed from the first to the last.
- The path with story events switched off (`signal_jump`) was not changed.

## Verdict

PASS at the level of run `tail1`.

## Next

The unbroken run `ung14` and its record.

# T1507: The story drive picks the row of the list a mission's end opens (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1507 |
| **Gate** | P11 story progression (#221, item 1: one unbroken New Game run) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497 (the drive locks on in a mission), T1505 (the step's waited signal) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 8488a853 plus this change (test build `binK`) |

## Fault

A chain run from step 893 (`tail1`) went through the ending, the save and the title's load into
the after-game and ended at step 1030 with code 1. Twilight Town's Sandlot, the first Struggle
match: the match was won by play, its end opened the list ("again" / leave), and nobody pressed
on it until the room's run ended. A fault of the test aid only: a player presses.

It had not shown before because the drive raised the step's signal before a match could end.
Since T1497 the drive locks on, Sora's attacks land, and a match can be over first.

## Change

- `mission_choice.rs`: in an unattended run with the story drive, the list gets Up, Down or
  Decide every tenth tick toward the row whose result raises the signal the drive's step waits
  for; with no such row, toward the leaving row. Each press is logged (`story_drive_choice`).
- `story_drive.rs`: `waits_for()`, the waited signal of the step without a flag.
- `visual/pause_definition.rs`: the list's results and the keys toward a row (test aid).

## Steps and evidence

Logs are private, outside the checkout.

- `tail1`, the last room: the match ends at tick 3143, the list opens at 4143, no press, the
  run ends at 9400.
- Chain run `mc1` from step 1029 with the mission ended by the tour aid at tick 700: the list
  opens at 1700 with results [4, 3]; the drive presses Down, Down, Decide; result 3 raises the
  step's signal, the match starts again, and the walk goes on to step 1040.

## Checks

| Check | Verdict |
| --- | --- |
| The drive takes the "again" row for step 1030 | PASS (`mc1`) |
| The leaving row for step 1031, a match won by play twice | NOT RUN (the match's second end was raised by the stand-in in `mc1`) |
| Other missions that end in this list (kinds 2, 25, 32, a repeat clear) | NOT RUN |
| `rustfmt --check` on the three files | PASS |
| `cargo clippy -p main -p visual --locked` after this change | PASS for this change (12 older warnings, none in the three files) |
| The exe's entry for the list's result | PASS (decompiled: the first entry of the signal whose argument is -1, which is what the rewrite's search returns for -1) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |

## Uncertainty

- Whether a match ends by play before the stand-in raises its signal depends on where the hits
  land; both paths now go on.
- The exe's list result does not go through the common signal raiser: it looks the entry up
  itself and jumps by it. The rewrite sends the signal through its story signals with -1, which
  picks the same entry; whether the common raiser's other effects (the mission's trigger, the
  objects' signal) are rightly left out there was not compared.

## Verdict

PASS at the level of run `mc1`.

## Next

The unbroken run on a build with this change.

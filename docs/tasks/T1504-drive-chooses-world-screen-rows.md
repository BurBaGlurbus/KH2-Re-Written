# T1504: [Test aid] The story drive opens a world screen and chooses the row a step waits for (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1504 |
| **Gate** | P11 story progression (#221, item 3: fewer stand-ins) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497, T1502 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 to T1502 and this change (test build `binH`) |

## Question

After T1502, the raise stand-ins with no sender in the room were mostly signals 0x3c to 0x41 and
0x2e / 0x2f. What sends them?

## Finding

A row of a world screen. The job board's rows answer with 0x3c to 0x41, Phil's training screen
with 0x2e and 0x2f, the Land of Dragons soldier's with 0x2f to 0x31. The room holds only the gate
or talk that opens the screen (signal 0x62 for the job board); the answer is raised when the
screen closes, which is why the census found no sender.

## Change

- `visual/world_menu.rs`: `Spec::answers` (the signals a screen's rows answer with) and
  `RowMenu::press_toward` [Test aid] (the next press toward a row and its Yes: Up or Down to the
  row, Decide, Left to Yes, Decide).
- `story_drive.rs` (the test aid): for a step's signal, the drive looks for a row screen whose
  rows answer with it and for the gate or talk in the room that opens that screen, takes that
  command, and remembers the wanted answer for the step. Several screens answer with the same
  numbers, so each is tried until the room has its opener.
- `world_menu_room.rs`: on a screen the drive opened it presses toward the wanted row. It still
  backs out of any other screen.

## Steps and evidence

Chain runs from step 29. Logs are private, outside the checkout.

- `jb1`: tt07's board (step 36) was opened by its gate and the row chosen: the screen closed with
  answer 0x3f and the job's programs loaded. tt06's three steps were still stood in for: the first
  screen that answers with 0x3c is another world's, and its opener is not in the room.
- `jb2`, with each screen tried: steps 30, 32, 34 and 36 all played. The screens closed with
  answers 0x3c, 0x3d, 0x3e and 0x3f, and each job loaded.

## Checks

| Check | Verdict |
| --- | --- |
| Job board rows chosen by play | PASS (4 of 4 in `jb2`) |
| Phil's screen, the soldier's, the other worlds' rows | NOT RUN (the next unbroken run) |
| `rustfmt --check` on the three files | PASS |
| `cargo clippy -p main -p visual --locked` | PASS for this round's lines (12 warnings in lines this round did not write; `-D warnings` would fail on them) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- A row that is refused (greyed) is not chosen: the drive backs out and the raise stand-in
  follows.
- The ship screen and the carpet's pages are not covered (their answers are not rows of a list).
- The unbroken run that was going while this was written is on the build before T1502, so its
  counts include neither change.

## Verdict

PASS (test aid) at the level of run `jb2`.

## Next

The unbroken run's record. Left without a sender: 0xa1 (6 steps, a jump to the world map), 0x7
raised in missions (3), and four single ones.

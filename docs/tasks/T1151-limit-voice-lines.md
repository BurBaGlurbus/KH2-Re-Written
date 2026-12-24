# T1151 — Party limits: a motion's voice lines go to the limit's voice; Mushu speaks in Mulan's limit (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the party limits in the test room only; no gate moves. Prerequisites: T721 (the limit files and their banks),
T1135 (Mulan's second weapon object, Mushu). Build identity: local `main` at `a7c67a52` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits
were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated
at each run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\mf1` .. `mf6`):
  - FUN_14040dd70 (the frame triggers), its case 0x1e;
  - FUN_1403d8ae0, FUN_1403ce580, FUN_1403da8b0, FUN_1403dad90;
- a count of frame trigger 0x1e in 18 limit files, made with a local, uncommitted change to the `motion_triggers`
  example;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\mv2` and `mv3` (`limits-area-mu.json`,
  `KH2RW_GUEST_LIMIT_TOUR=1 KH2RW_TOUR_SORA_HP=999`, 1,750 frames).

## What was left

T1135: "Mushu's own motion triggers (sounds, attack windows, effects) aren't read."

## What the game does

- Frame trigger 0x1e asks for a voice line (FUN_14040dd70 case 0x1e → FUN_1403d8ae0):
  - The first parameter is the line. The second is the priority, or 0 when the trigger has only one parameter.
  - The request goes to the running limit's own voice player (limit +0x58).
  - With no limit running, or a limit without that player, nothing happens.
- FUN_1403ce580 is the voice player's request. It is the same one an object's voice uses (the room's `VoiceSlot`): a
  request is kept when nothing waits or plays, or when its priority is at least the held one.
- Mulan's file has the only limit voice bank (`voice/battle/us/mushu`, bank 5218).
- Its four 0x1e triggers are all in Mushu's clips (key `0062`):

  | Clip | Frame | Line |
  |---|---|---|
  | A941 | 50 | 10 |
  | A942 | 12 | 1 |
  | A943 | 5 | 5 |
  | A944 | 60 | 13 |

- The same clips have frame triggers 1 with elements 9 to 16 (A941) and 0 (A942).
- Auron's, Goofy's second and Sparrow's files also have 0x1e triggers (2, 1, 1). They have no voice bank.

## Changes

- `party_room::loading`: a member's clip keeps the frame triggers of weapon slot 1's motion (`weapon2_events`), for the
  set's clips and the limit's own.
- `party_limit`:
  - The limit keeps its voice bank's number.
  - A scene object's frame trigger 0x1e asks the limit's voice for the line.
  - So does weapon slot 1's clip, scanned each tick for the frames the member's clip has passed.
  - The room's voice slots play the line. The log gains `party_limit_voice`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Mulan's limit in mu00 (`mv2`), first version | FAIL: no line. The scan read the controller's clock, but the scene plays the limit's clips on the member's state |
| The same after the fix (`mv3`) | PASS. The limit starts at 1001. Mushu's lines play from bank 5218 in this order: <br>• line 10 at 1052; <br>• line 1 at 1213, 1249, 1285, 1321 and 1357 (the repeated follow-up); <br>• line 5 at 1385; <br>• line 13 at 1580 |
| Heard by a person | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The limit's voice player is taken to exist only for a file with a voice record. Auron's, Goofy's and Sparrow's
  0x1e triggers do nothing here.
- [I] The lines play centred: where the limit's voice player sounds from was not traced.
- [I] A line still playing when the limit ends is not stopped.
- Mushu's frame triggers 1 (his effects) are not started. Which container and which bone the game binds them to was
  not traced.

## Verdict

PASS for the change: a limit motion's voice lines reach the limit's voice, and Mushu speaks during Mulan's limit.

## Next task

#191: Mushu's effects (frame trigger 1), and the room's own test enemy, which isn't pushed.

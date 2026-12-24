# T1292 — Atlantica: a musical's result reaches the field (#192)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1292 |
| **Gate** | G-WORLD (Atlantica), no gate advanced |
| **Owner** | Claude (issues pass, 2026-12-14) |
| **Prerequisites** | T462 (the musicals' rules), T1094 (song select) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite on local main after 6324c970 |

Private evidence: `%LOCALAPPDATA%\KH2FinalRewrite\research\world-players-20261107\musical\musical-spec.md` (sections 1.4 and 2.6). Runs are in `%USERPROFILE%\kh2-issues-out\pass-20261214\runs\mu902*` and `mu900*`.

## What the original does

- Op 0x51 signal 101 (FUN_1402dbd40) raises field signal 0x87 through FUN_1403aabe0. Every musical except 900 has one, after signal 100.
- The event's end path (FUN_1402cc0b0 → FUN_1402d9e10) sets +0xd8d, "ran to its end". Teardown (FUN_1402c85b0 → FUN_1402d9ea0) then starts the task FUN_1402d9a40. It raises field signal 0x12 when the song was cleared (+0xd8e), else 99.
- FUN_1403aabe0 hands the numbers to the area's receivers: the mission (FUN_1403f4980), the world scripts and the area's entries (FUN_1403f60d0). Nothing in the musical code writes the save or a story flag. Progress, retries and flags belong to the area's own script.

## Before

The musical judged the song and showed CLEAR or FAILED. Nothing left the event: the field it returned to never heard the result.

## Changes

- `cutscene::musical`:
  - reads op 0x51 signal 101's frame and raises 0x87 once the event passes it;
  - when the event finishes, raises 0x12 for a clear, else 99;
  - logs each as `musical_signal`.
- `story_events::raise_after_event` keeps the codes in a static until the field the event returns to is up. On that arrival they go into `mission_signals`, as signals raised in the area (`story_event_signals` in the log). The mission, the world scripts and the story entries then take them as any other.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --release --locked`; rustfmt on the two files | PASS |
| Event lm:01:902 unattended, `--then-room` an lm01 room (`mu902`) | PASS on the event side: song cleared (max combo 12, score 3300); 0x87 raised at tick 6048, 0x12 at tick 6100; the room then started. The room had no log, so its side was not seen in this run. |
| Event lm:02:900, then the lm01 room with `KH2RW_STORY_EVENTS=1` and a one-off print in the room (`mu900b`; the print is not in the commit) | PASS: song 900 cleared, 0x12 raised at tick 4542; the room took `[18]` into its mission signals at its first arrival tick. Without story events (`mu900`) the room drops them, as it drops the gift notices. |
| What lm's area scripts do with 0x12 / 99 / 0x87 | NOT RUN (not traced) |
| Played by hand, against the installed game | NOT RUN |

## Uncertainty

- [I] The exe raises 0x87 while the area is still loaded under the event. The rewrite leaves the room for the event, so the field gets 0x87 when it is back, together with the end's signal.
- [I] A skipped musical: if skipping still runs the end path, the rewrite raises 99 (no clear). That the skip goes through FUN_1402cc0b0 is not checked.
- A part started as a process of its own (not the one-window host) does not see the static, as with the gift notices.

## Verdict

PASS at build and run level, from the song's end to the room's signal list. What lm's own scripts then do with the signals is NOT RUN.

## Next

#192: the note prompts at the singer's bone (FUN_1402ddd10's placement), the button glyph, the rings' countdown, GAUGE3 / GAUGE4, the swim dash and the dolphin (their messages 0x1a6 / 0x1a5 have no sender found).

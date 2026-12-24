# T980 — Cutscenes: the area's ambient bed plays under events; recaps and movies fade it; 0x42 sorted (#177, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T980 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T500, T881, T117 (room ambient bed) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscenes-sound` off local main 5a0a5b3d |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\` (`refs-*.txt`, decompiles `d1`..`d6`, disassembly `dda80.txt\1401dda80.asm`, `data1.txt`). Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\` (`run-amb.sh`; `amb-lm04`, `amb-recap`, `amb-movie`).

## What the exe does

- **The sound request list** `DAT_140ad93b0` (0x38-byte entries; FUN_1401deb50 links one in). Byte +0x34 is the state (1 start, 2 playing, 3/4 end), +0x35 the kind, +0x28 flags, +0x2c the volume (0x3fff).
- **Kind 2 is the area's ambient bed.** Only FUN_1401ddde0 and FUN_1401dea60 make kind-2 requests. FUN_1401ddde0's callers are FUN_140155380 / FUN_140155340, which start the bed from the area's 12soundinfo row (+6 bank, +8 number) into the handle `DAT_1407176dc`, and a Gummi caller (FUN_140212460). The field starts it with the area, so it plays under the area's events.
- **Volume is applied once.** FUN_1401ddd60 gives the start volume: ×0.8 (DAT_140585c7c) with flag bit 2, 0 with bit 3. FUN_1401dda80 calls it only in state 1. In state 2 a kind-2 request is left alone (disassembly 0x1401ddb1d jumps to the return). The pause hook FUN_1401df730 is a 3-byte stub that returns 0.
- **0x42 SeqBgse** (FUN_1402d8ba0) sets bit 3 (FUN_1401df0a0) when its byte is 0, or clears it (FUN_1401df060). The event start (FUN_1402cc3c0 / FUN_1402cc4b0) sets bit 2 (FUN_1401de960). The event end (FUN_1402cc0b0) clears bit 2, and clears bit 3 unless a `sec`/`sec2` movie played (DAT_140b66008, FUN_1402db1c0). A bed that is already playing never reads these bits. So on PC, 0x42 changes nothing you can hear.
- **Recaps fade the bed.** In an event whose name is in the recap list (0x140740750), each 0x15 subtitle record calls FUN_140155260, which fades the bed over 0x1e0 (2 s). The event end, FUN_1402cbe30, starts it again (FUN_140155340).
  - T881's spec line called this "the field BGM". It is the bed.
- **A movie fades the bed.** A 0x44 movie record (FUN_1402db1c0 → FUN_140155750) fades the bed over 0x1e0 and forgets the stored row, so it starts again with the next area load.

## Changes

- `cutscene::load`: `Loaded::ambient`, the event area's bed from 12soundinfo. Its bank is read with the 256 MiB stream limit, and the bed is in the load summary.
- `cutscene`:
  - the bed plays from the event's start on its own key and is decoded ahead;
  - it fades out over 2 s at a recap's first subtitle record or at the movie record;
  - the pause menu holds it and Skip Scene stops it (`EVENT_KEYS`).
- Doc fixes: `event::project` (the bed, not the music) and `data::event_script::Command::MapSound` (the PC behaviour).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p data -p event -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `amb-lm04` (lm:04:502, skipped at 240) | PASS: bed 12001 found and started at tick 1; no fade |
| `amb-recap` (lm:04:411s, skipped at 900) | PASS: bed 12001 started at tick 1, faded at frame 21 (its first subtitle) |
| `amb-movie` (tt:01:100, `opn`) | PASS: bed 3003 started and faded at the movie record |
| Listening check against the installed game | NOT RUN (burba's ear check) |
| Test suite | NOT RUN (project keeps about two tests; none covers this) |

## Uncertainty

- [U] Whether the event start's bit 2 (×0.8) reaches a bed that starts in the same tick as the event. That would need the area load and event start order. The rewrite plays the bed at full volume.
- [I] The bed starts with the event player. The original's bed already runs from the area load, so a movie's fade begins from a bed that has been playing.
- The room's spot sounds (T522) are not played under events. They are not kind 2, and their event behaviour is not traced.

## Verdict

PASS at build and unattended-run level. #177's 0x42 is sorted: on PC it has nothing to play. The map ambience it was waiting for now plays.

## Next

- #177: the texture fade's consumer (+0xaa4), field objects (0x4D), light rigs (0x4E, lighting thread), foot IK (0x1C).
- #182: spot sounds under events; the ear check.

# T984 — Cutscenes: characters out of the bloom, the field track under events, sound kept in step (#177, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T984 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T980-T982, T291 (glow pass) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-fixes` off local main cd0d9c8f |

burba's report (2026-11-27), with a rewrite capture and a capture of the original at the same subtitle of hb05 event 402 (msg hb 12559, frame 986):
- characters glow;
- effects don't show;
- the wrong music plays;
- sounds play before the action.

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\` (`run-fix.sh`; `fix-a` as found, `fix-b` with `KH2RW_GLOW_OFF=1`, `fix-c` and `fix-d` after; `hb05-402.txt` is the event dump).

## What was wrong

- **Glow.** The event player drew its actors with a plain `StandardMaterial`, so its opaque draws wrote their texture alpha (1) into the glow pass's stencil channel. Every character bloomed. `fix-b` (pass off) showed the characters right and the computer screen without its glow.
  - The room draws actors with the fog material. There a model writes class 0, or class 1 where a vertex alpha is over 0x80 (FUN_1401bb350).
- **Music.** hb05 402 has no SetBgm. Its frame-0 PlayBgm (start 0, end 1, fade 1) fades slot 0, the field track already playing, to 0x1800 over 1.33 s. The event player started with both slots empty, so the scene had no music.
- **Sound timing.** The clock started with the first update, before the scene had drawn, and only unattended runs held it. Two stalls made it worse:
  - the first long scene sound was decoded on the game's thread as it started;
  - Bevy drops a long frame beyond 0.25 s (`Time<Virtual>` max delta).
  
  The picture fell behind sound that was already playing.

## Changes

- `cutscene`:
  - actor parts use `FogMaterial` (`add_fogged`), so they are fogged and keep the room's stencil;
  - a part whose corner colours have alpha over 0x80 gets the `UV_1` glow class, as the room's models do. The f_hb660 computer screen keeps its glow.
- `cutscene`, start gate: the clock is held for every run until the scene has drawn 3 frames with its music decoded (30 frames for unattended runs, as before), and it catches up on frames up to 2 s long.
- `cutscene`: every sound the event's records start is decoded during loading.
- **Field track:**
  - `--event <w>:<a>:<name>@<bgm>` (`load::EventId::parse`): the track starts on slot 0 at 0x3000 before the event's first record, and the event's own records fade or replace it;
  - the room passes it for story events (`story_events::with_field_track`). That is the pair playing when the event's area is the current one, else the area's arif row (`AreaSource::field_track`);
  - the Theater passes the area program's own pair (map script 0x10) when it sets one.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `fix-d` (hb:05:402@98, frame 1000) | PASS: Goofy and Donald draw without the bloom halo; the computer screen keeps its glow, as in the original capture |
| `fix-c` log | PASS: slot 0 starts the field track, then frame 0's record fades it toward 0x1800; the scene sounds start at frames 0, 295 and 726 |
| hb05's real field track | NOT RUN: the run used 98 by hand; the room's own hand-over was not run |
| Listening check of the timing against the original | NOT RUN |
| "Effects not showing" | NOT RUN: hb05 402 has no effect records. The report does not say which effects, so none was changed |

## Uncertainty

- [I] The field track restarts from its top in the event player. The original's keeps playing from where the field was.
- [I] For an event in another area, the field track is the arif row's, without that area's ARD override.
- The picture still differs in details (the computer's open panels at that frame).

## Verdict

PASS for the glow and the music at run level; the timing fix is NOT RUN by ear.

## Next

- Ask burba which effects are missing (scene and moment).
- The field track's position carried over from the room.

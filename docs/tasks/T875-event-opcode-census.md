# T875 — Cutscenes: opcode census over every installed event; the decoded commands the player never acts on (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T875 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 35) |
| **Prerequisites** | T500 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126e` (no code change) |

Run:
- `cargo run -p data --release --example event_census --locked -- <Steam-root> <manifest>`;
- output in `%USERPROFILE%\kh2-issues-out\pass-20261125\event-census-r35.txt`.

## Findings

- **The decoder.** 951 installed events (ARD type 22 entries) decode with 0 undecodable. Every opcode met (0x00 … 0x53, 70 kinds) decodes with 0 raw records, and there are no raw load sub-records. The first half of #177's "Done when" (no opcode falls through as raw) holds at the decoder.
- **The player.** A search of every crate for each `event_script::Command` variant finds 17 of 76 that no code matches, so the event player decodes them and does nothing with them: `Map`, `Setup`, `StopEffect`, `Separator`, `Ik`, `TextureFade`, `ObjectCamera`, `SystemScreen`, `SequenceEffect`, `ObjectPause`, `MapSound`, `Spawn`, `FollowPlayer`, `CameraDamping`, `MapObjects`, `Lights`, `WallClip`. Some may be structural (`Separator`) or read elsewhere by field (`Map`, `Setup`); that was not checked one by one.

## Checks

| Check | Result |
| --- | --- |
| Event census | PASS: 951 events, 0 undecodable, 0 raw |
| A scene from each world played with nothing left out | NOT RUN: the 17 unhandled commands come first |

## Verdict

PARTIAL for #177: decoding is complete; the player leaves up to 17 command kinds unplayed.

## Next

#177:
- check the 17 one by one (structural, read elsewhere, or unplayed);
- play the unplayed ones;
- then one scene per world.

# T982 — Cutscenes: event music on the two BGM slots with the exe's levels and fades (#177, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T982 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T981 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscenes-sound` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `d9` (FUN_1402cf490 player, FUN_1402cf5d0 loader, FUN_1402cf640 skip);
- `d10` (FUN_1402cf3b0 SetBgm, FUN_1401dc2c0, FUN_1401dc290, FUN_140155fa0);
- `d11` (FUN_1401df310, FUN_1401df370, FUN_140138880, FUN_140138d20);
- `ds2` (disassembly of the 1/1 branch);
- `data2.txt` (the two tables).

Census: `%USERPROFILE%\kh2-issues-out\cutsound-t980\list-bgm.txt` (`event_census --list 2e,2f,30`): 1087 PlayBgm, 304 SetBgm and 303 ReadBgm records. Runs: `bgm-al00`, `bgm-hb05`.

## What the exe does

- **0x30 SetBgm** (`@4 frame, @6 slot, @8 bgm`, FUN_1402cf3b0):
  - stops slot 1's track if it plays;
  - loads the track into the slot (FUN_1401e03e0). Slot 2 loads slot 0 and sets both slots' ids;
  - sets the slot's kept level to 0 (FUN_140155fa0).
- **0x2E PlayBgm** (`@4 frame, @6 continue, @8 start, @9 end, @a fade, @b slot`, FUN_1402cf490). The levels are DAT_1405b8f90 {0x3000, 0x1800, 0}. The fades are DAT_1405b8f80 {0x14, 0x28, 0x50, 1}, times 8 (FUN_1401dc290), in 1/240 s (FUN_1401df310: 0.67, 1.33, 2.67 and 0.03 s).
  - **Start 0, end 0:** wait for the load (FUN_1401dc340, the event clock held), then start the slot's track from the top at 0x3000 (FUN_1401dc2c0 stops the slot's old voice first).
  - **Start 1, end 1:** wait for the load. If slot 0 plays, fade the slot to 0x1800 with the level passed as the fade length (0x1800 × 8 units, 204.8 s). Otherwise start it at 0x1800.
  - **Any other pair:** fade the slot to the end level over the fade length. The start level is not read.
  - `continue` sets DAT_140b64f9d bit 0: on Skip Scene the kept levels are applied to the field's BGM (FUN_1402cf640).

## What was wrong

The rewrite played only the first SetBgm's track, at the first PlayBgm with end level 0, at 0x3000. It never faded or stopped a track, never used slot 1, and never changed track. For example, al00 101 starts track 127 at 0x1800 on slot 1 at frame 836. The old code would have waited until frame 3091 and played 128 instead.

## Changes

`cutscene`:
- `music_cues` reads the records in frame order;
- `bgm_action` holds the PlayBgm rules;
- two `BgmSlot`s, each with its own key (`MUSIC_KEY`, `MUSIC_KEY + 1`);
- a start waits, without moving on, until its track is decoded. It then plays at the track's level × the record's level, and fades go to the track's level × the end level;
- SetBgm stops slot 1;
- the pause menu holds both slots, Skip Scene stops both, and records are logged (`bgm_set`, `bgm_play`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `bgm-al00` (al:00:101, skipped at 900) | PASS: slot 0 = 128 at frame 0, slot 1 = 127 at frame 27; at frame 836 slot 1 starts 127 at 0x1800 (`Start(6144)`) |
| `bgm-hb05` (hb:05:422, skipped at 2800) | PASS: frame 0's fade on slot 0 has nothing playing; 98 set at 111; at 2317 starts at 0x3000; at 2754 fades to 0 over 0.67 s |
| Listening check against the installed game | NOT RUN |

## Uncertainty

- [U] The field's own track playing into an event is not carried. hb05 422's first record fades slot 0, which in the game is likely the field track. The event player starts with both slots empty.
- [U] Whether loading a new track into a playing slot 0 cuts it at once. The rewrite lets it play until the next start.
- `continue` and the kept levels only matter for the field after the event. They are not built.

## Verdict

PASS at build and unattended-run level.

## Next

- Carry the field's track (and its level) into the event as slot 0, and apply the kept levels back to the field after the event.

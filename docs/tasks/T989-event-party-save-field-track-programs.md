# T989 — A room's save gives a cutscene its party, Drive form and weapons; the field track carries on; effect programs 134 and 193 (#177, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T989 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T982, T987, T988 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-open` off local main b1ba17a1 |

burba (2026-11-27): "do everything thats still open and reduce tests". This record takes T988's open items; T990 and T991 take the rest.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `d32` (FUN_1403dfeb0), `d40` (FUN_1404c7f80, FUN_1404d6860, FUN_1404d6880), `d41` (FUN_1404d6780, FUN_1404d6970, FUN_1404d6a30, FUN_1404d6b50), `prog.txt` (the program table rows).

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\`: `open-dc06`, `open-party`, `open-music`, `open-room.jsonl`, with `open-dc06-compare.jpg` and `open-party-sheet.jpg`.

## What the exe does

- **Stand-ins (FUN_1403dfeb0):** the player's object is `memt` member 3 + form when the save's current form is not 0 (FUN_140405190 with DAT_1409acdd4); the second and third objects are the members the world's party bytes name; the high-detail Sora is member 11 + form; a weapon stand-in is its holder's weapon set (+0x4e) at the equipped item.
- **pppDrawMdl (program 134):** the row has a draw alone, FUN_1404c7f80: the model of key +4 in the part's colour, with no extra matrix and no depth-only form.
- **pppKeLnsFls (program 193):** the lens flash without a part block. Its create is FUN_1404d6860 and its update FUN_1404d6b50 (bind the lens block and the shape on its key). Its draw FUN_1404d6880 hands FUN_1404e2370 the size, the reach and the two axis modes read from the key (+0xc, +0x10, +0x12), where pppKeLnsFlsT keeps them in the part.

## Changes

- `cutscene::load`:
  - `load` takes the room's hand-over save. `world_party` tests the `memt` rows against its story flags, reads the world's party bytes (an unset row reads as the room reads it, `game_save::world_party`), the current form and the equipped weapons;
  - an empty party slot keeps Donald's or Goofy's object;
  - the summary prints the party's objects.
- `cutscene`: `--party-save` reads the hand-over save. The room passes it when it starts an event (`story_events`), the Theater and the Cutscenes screen do not.
- `field_music` (new): the part playing the field track notes where it is; the next part to start the same track seeks there plus the time passed. The room notes each tick and resumes at its start; the event player resumes on the first tick slot 0 plays the field track, notes afterwards, and forgets when another track takes slot 0.
- `audio::Mixer`: `position_seconds`, `seek_seconds` (wraps within the loop).
- `effect`: `lens::LNS_FLS` (193) and `models::DRAW_MDL` (134).
- `world_map::present::widget_faces`: uses `Patch::shown_at`, so a record without an image shows the part's own material (T987's rule).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p audio -p effect -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `open-dc06` (dc06 102) | PASS: no `effect_unsupported` line (two before); the lamps' lights show |
| `open-party`: dc06 102 with `--party-save` and a save in Valor Form, Sora's second Keyblade, Goofy second | PASS: party line 85, 93, 92, 200, 104, 109, 108; Sora is P_EX100_BTLF in the captures |
| `open-music`: hb05 402 with field track 98 and `KH2RW_FIELD_MUSIC_AT=30` | PASS: `field_track` resumed at 30.0 |
| `open-room.jsonl`: tt07 room with `KH2RW_FIELD_MUSIC_AT=30` | PASS: `bgm_start` track 118 resumed at 30.0 |
| A room, an event and the room again in one run | NOT RUN |
| World-map faces in a talk scene | NOT RUN |
| Compared with the installed game, or by ear | NOT RUN |

## Uncertainty

- [I] The item's place in its holder's weapon set is taken as the item record's +4 value, as `keyblade_model` does.
- [I] What FUN_1403c32e0 gives an event for a member the party does not hold is not traced; Donald's or Goofy's object stands.
- [rewrite design] `field_music` stands for the game's one BGM stream. Its note lives in the process, so parts chained as separate programs start the track from its top.
- The second run of the room does not fade back from a kept 0x1800 (T990).

## Verdict

PASS at build and run level.

## Next

T990.

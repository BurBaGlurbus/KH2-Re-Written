# T990 — Two-skin models load and their texture fade plays (0x21); the last stand-ins; a faded-out field track restarts (#177, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T990 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T989 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-open` off local main b1ba17a1 |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `find-aa4.txt`, `find-7e8.txt`, `d50` (FUN_1403cc730, FUN_140430550, FUN_1404305d0);
- `refs-abad48.txt`, `d51` (FUN_140155980, FUN_1402cf640, FUN_1402cf3b0, FUN_140155840, FUN_140155d50), `d9` (FUN_1402cf490);
- `tim\` (the texture entries of seven models, headers read only).

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\open-he06` and `open-he06-sheet.jpg`.

## Found

he06 109 was rejected at load: "inspection texture count 0 + 8 outside 1..256". The T988 build rejects it the same way. H_HE040's texture entry starts with -1, which the reader took for a texture with no images.

## What the data and the exe show

- **Texture container:** an entry whose first word is -1 holds a count, then that many offsets, then that many whole textures, each with the ordinary header. 23 object models have one, each with two sets (`texture_set_census`): Hades' models, the Dark Thorn, Hercules' GOD, WEAK and BTL models, F_AL070's three crystals, F_TR020 and the M_EX500 models.
- **0x21 TexFade (FUN_1402d1700):** entity +0xaa4 = {value = from, rate = (to - from) / length}. FUN_1403cc730 steps it each tick, keeps it in 0..=1 and writes it to +0x7e8 as a byte (value x 255). For entries whose +0x4c is 5000 or 5002 it also calls FUN_1403cd5d0 per slot.
- **Kept BGM level:** every PlayBgm stores its end level per slot (FUN_140155fa0, DAT_140abad48). When the field takes the music back (FUN_140155980) a kept 0 starts slot 0 from its top at 0x3000 (FUN_1401dc2c0(0, 0x3000, 0x3000, 0, 0, 0)); any other level below 0x3000 fades back over 0x14 units.
- **Stand-ins (FUN_1403dfeb0):** 0x2c0 is the weapon of object 0x65 (P_HE000), seven events; 0x62a and 0x62b are objects 0x40b and 0x40c, swapped when DAT_142ae7d40 is 0x40b, one event (al03 115); 0x319, 0x31a and 0x3ee are in no installed event.

## Changes

- `data::model_texture::sets`: the sets of a container.
- `data::model_inspection_textures`: `read_textures` reads a container's first set, with the replacements made for its bytes, and keeps the second in `InspectionTextures::second`; `read_texture_set`, `texture_set_count`.
- `cutscene`:
  - `texture_fade`: an actor's fade value at a frame;
  - an actor with fades and a second set gets each part drawn again on the same mesh in the second skin (`SecondSkin`), blended by the fade value and hidden at 0;
  - a load error names its model;
  - `BgmSlot::level`: a field track left at level 0 is forgotten, so the room starts it from its top.
- `cutscene::load::stand_in`: 0x2c0, 0x62a, 0x62b.
- `data` example `texture_set_census` (names and counts only).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p audio -p data -p player -p world_map -p visual -p effect -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `open-he06` (he06 109, captures at 2470, 2500, 2540, 2600, 2700) | PASS: the scene loads; Hades is blue at 2470 and red from 2500, as the records at 2479 and 2514 ask; party line ends with 112 (W_HE000) |
| The other 26 events with those four models | NOT RUN |
| al03 115 (0x62b) | NOT RUN |
| A field track faded out by an event, then the room | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] What the model draws with the +0x7e8 byte is not traced (no instruction reads it by that displacement). The second-skin reading rests on the data: every faded actor checked (H_HE040, B_HE030, B_BB100, F_TR020) holds a two-set container, H_HE010 (not faded) does not, and Hades turning red at "You are FIRED!" matches the original scene.
- [I] The second skin is drawn blended over the first; whether the exe cross-fades both or swaps textures per pass is not known.
- FUN_1403cd5d0 for entries 5000 and 5002 is not built.
- [I] DAT_142ae7d40 is taken as not 0x40b.
- The room does not fade back from a kept 0x1800: it starts at its full level.
- The room's enemy catalog still loads a container model without textures (`enemy_catalog::load_entry_kind`'s "-1 profile" note). That file is the enemies thread's; the reader it needs is here.

## Verdict

PASS at build and run level.

## Next

- Left open, each on a system the event player or the field does not have:
  - 0x4D (32 records): field objects during an event;
  - 0x1C (158 records in 39 events): foot IK, with #164's ground placement;
  - 0x4E (36 records): light rigs, with the actor lighting of the lighting thread;
  - face animation of field characters (no TEXA worker runs on them in a room).
- A load-only pass over all 951 events would show any other event that is rejected (about an hour; not run).

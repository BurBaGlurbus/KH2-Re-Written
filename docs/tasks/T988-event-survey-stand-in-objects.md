# T988 — Cutscene survey: stand-in objects become the world's party; map effect textures; loop-aware triggers (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T988 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T986, T987 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-survey` off local main 06e3b8d5 |

burba (2026-11-27): "any other issues you can find in cutscenes?"

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `d30`..`d33` (FUN_1403dfeb0, FUN_140405190, FUN_1403c32e0, FUN_1403c3320, FUN_140419290, FUN_1403e0460, FUN_1403e0660);
- `find-23b.txt`, `str-actor.txt`.

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\survey\`:
- `sv-*`: 15 events, one per world, captured at each subtitle; `sheet-0..7.jpg`;
- `s2-*`, `s3-*`, `s4-*`: re-runs after the fixes; `sheet-s2.jpg`.

## Survey

One event per world, the one with the most animation records among those with at least four subtitles and under 1400 frames: al00 106, bb02 104, ca24 214, dc06 102, eh14 118, hb16 409g, he08 133, lk03 110, lm02 108, mu12 201, nm10 205, po03 203, tr04 114, tt05 405, wi05 130. All 15 ran to their skip frame.

| Finding | Verdict |
| --- | --- |
| Sora in his base clothes in wi05, nm10 and tr04, while Donald and Goofy wore their world forms | Bug, fixed here |
| Sora's Keyblade and the members' weapons in their base models in wi05 | Bug, fixed here |
| `effect texture missing: no DPD` in 7 of the 15 events: T986's map effects were drawn transparent | Bug in T986, fixed here |
| Effect triggers and bound effects read the unlooped motion time (T986's open item) | Fixed here |
| Captures with no subtitle where a record shows one (hb16 409g 12662, lk03 110 4929, lm02 108 5045, mu12 201 4437) | Not a bug: those messages are empty, or hold only a 0x14 code |
| bb02 104's balloon 0x14fc "not found; sys 0xadc instead" | Not a bug: the id is dc.bar's; the exe's search falls back the same way, and the window opens and closes within a frame |
| 6412 texture changes in tt05 405 | Not a bug: the crowd's townspeople each play their talking animation |
| dc06 102: effect programs 134 and 193 are not in the effect player, so those instances are stepped but not drawn | Open (effect player) |

## What the exe does (FUN_1403dfeb0, the object entry lookup)

Events name stand-in objects, and the lookup swaps them:
- **0x236 and 0x23b (model ACTOR_SORA):** the player's object. That is `memt` member 3 + form in a Drive form (FUN_140405190 with DAT_1409acdd4), else the member the first party byte names.
- **0x237 and 0x238:** the second and third party members' objects (FUN_1403c32e0).
- **0x23c:** `memt` +0x26, member 11, or members 12..17 by form (FUN_140419290).
- **0x23d, 0x23f, 0x240:** the weapon object of the player (entry 0x236) or of `memt` members 1 and 2: the entry's +0x4e weapon set through FUN_1403ef8b0.
- 0x319, 0x31a, 0x3ee, 0x62a, 0x62b and 0x2c0 have their own rules.

## Changes

- `cutscene::load`:
  - `world_party` reads `memt` and `arif` from 03system for the event's world and area (every story flag counted as set);
  - `stand_in` maps 0x236 / 0x23b, 0x237, 0x238, 0x23c, 0x23d, 0x23f and 0x240 to the world's objects before the entry lookup. The Keyblade is the Kingdom Key's place in the player's weapon set; the members' weapons are the first of their sets;
  - a stand-in whose object the entry table lacks stays itself.
- `cutscene::fx`:
  - the map container's DPDs are among those a texture key is looked up in;
  - bound effects and motion triggers use `Animation::motion_frame`, and triggers from the loop's start fire again after a restart.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `s2-wi05130`, `s2-nm10205`, `s2-tr04114` (`sheet-s2.jpg`) | PASS: P_EX100_WI (black-and-white), the Christmas outfit, and the Space Paranoids suit |
| `s4-wi05130`, `s4-he08133` | PASS: W_EX010_WI, W_EX020_WI, W_EX030_WI in wi05; W_EX010, W_EX020, W_EX030 in he08 |
| `s2-*` logs | PASS: no `effect texture missing` line in the eight re-runs (seven of the first 15 had them) |
| A trigger firing again after a loop restart | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] Every story flag counts as set, so `memt` rows for before a flag (Sora's first clothes, Roxas's days) do not apply in the event player.
- [I] No Drive form is carried into a scene.
- [I] The party bytes are taken as Donald and Goofy; a guest in the party is not.
- [I] The Kingdom Key and each member's first weapon stand for the equipped ones.

## Verdict

PASS at build and run level.

## Next

- The story flags and the equipped weapons from the hand-off save, when a room starts the event.
- Effect programs 134 and 193.

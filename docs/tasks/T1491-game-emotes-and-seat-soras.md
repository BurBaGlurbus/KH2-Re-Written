# T1491 — Mods play the game's own motions and Sora's voice lines (host API 1.12); every party player is Sora, seats 2-4 recoloured

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1491 |
| **Gate** | none moved (mod hooks and a party look for the rewrite-design multiplayer mode; no rule of the original changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-20: "instead of .mdl files. i want you to use animations from within the game and sound effects. moving during an emote should cancel the animation and sound, everyone else should be able to see this and hear this ... instead of having party memnbers be riku kaiari and roxas. make them all sora, but host is base sora and everyone else the same sora model but a different color pallet"; the mod side is `MP-009` in the KH2 Multiplayer mod's repository) |
| **Prerequisites** | T1490 (host API 1.10: `deck_party`, `other_pose`, posed bodies), T1374 (other players as real Soras), T1064 (code mods), the drive forms' kits (T720) and the battle voice tables (`drive_room::Voices`) |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; the main checkout on local `main` `951f0875` with other threads' uncommitted work (a duel thread's host API 1.11 `duel_speed`/`duel_effect` among it), which is not part of this change. |

Private evidence (outside the checkout, the emotes scratch folder): the one-game runs `view1` (35 candidate motions), `view2`, `view3` (the 11 emotes, cancels), the four-game runs `four1`, `four2` (lost: the PC at 100 % from other builds, the mod ran past its tick budget on the title), `four3` and `lobby1`; the pose sheets of every candidate motion (`poses/`, drawn with a private copy of `pose_sheet` that also reads event motions); the clothes-mask comparisons (`runs/mask-compare.png`, `runs/mask-differ.png`); the stage script `stage_hunks.py`.

## What changed

1. **Motions by name** (host API 1.12, group `models`): `model_motion_ticks(name, motion)` and `model_motion_bones(name, motion, time, flags, out, cap)`. A motion is named by text: a slot of the model's `obj/<name>.mset` in decimal, or one of its event motions as the event scripts name them (`ex/EEX00018E` reads `anm/us/ex/<name in lower case>/EEX00018E.anb`). The game reads it whole on a worker (`mod_hooks::read_motion`, up to 3600 ticks, 64 kept) and gives the bones each tick in the model's root space with the root's move taken out, the space `player_set_pose` and `other_pose` take, so a mod poses Sora (or another player's Sora) in the game's own motion. `model_motion_length` now shares the cache (`frame::MotionFrames`, keys `(model, motion name)`).
2. **Game sounds by id and Sora's voice** (group `sound`): `sound_game_id(id, gain, pitch, pan)` plays bank × 1000 + sound from the field's loaded banks (se000 is bank 0); `sound_voice(kind, line, gain, pitch, pan)` plays Sora's battle voice line `line` of 00battle's `vtbl` row `kind`, from the voice bank the field loaded for the world (`Voices::rows_of`, `frame::SoraVoices`). Each returns its voice for `sound_stop`.
3. **Every party seat is Sora** (`party_bodies.rs`, rewritten): seat 1 (the host) is Sora as the game draws him; seats 2, 3 and 4 wear the same model with the clothes recoloured (`SEAT_PALETTES`: Green, Purple, Orange), in every game, a game's own Sora too. The clothes are found in the install: texels Valor, Wisdom and Master Form colour differently from each other (`clothes_mask`, closed so a pattern recolours the whole cloth); a change every form makes alike (the hair's) and what they leave (face, eyes, skin) keep their colours. Each texel keeps its lightness and takes the palette's main colour, or its accent where the original is saturated (`recolor`, every mip level). A seat's Sora in a Drive form wears that form's own model recoloured with the same masks; the seat's HUD face (by the gauges and on the party page through `players::set_face`) is Sora's face recoloured with the mask from the three forms' faces. Riku, Kairi and Roxas, the drawn Kairi face (`visual::portrait`, `data::model_portrait`) and the `party-faces` folder are gone.
4. `drive_room.rs`: `FormSources::kit_model(form)` (a form's kit model name) and `Voices::rows_of(character)`.
5. [Test] The run log records a mod's game sounds (`mod_sound`: id, voice, gain, pan) and stops (`mod_sound_stop`).
6. SDK: `API_MINOR` 12, `model::motion_ticks`, `model::motion_bones`, `sound::play_id`, `sound::voice`. Docs: `api-reference.md`, `compatibility.md`, `FOR-AI.md` regenerated.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p code_mods` (motion names, a looping motion's frame, motion bones and a voice line through the API on a made snapshot, the newest `ADDED` entry is `HOST_API`'s minor) | PASS (34) |
| `cargo test -p main --lib party_bodies` (two forms' different texels are clothes, a hole filled, a change both make alike and untouched texels kept, a smaller mip level follows; the three palettes differ) | PASS (2) |
| `cargo clippy` on `visual`, `main`, `code_mods` (`--no-deps`, this change's files) and `rustfmt --check` on the changed files | PASS; a whole-workspace clippy is held by other threads' uncommitted code (not run as a gate) |
| One game, all 35 candidate motions (`view1`): every one read from the install and played with its sound | PASS |
| One game, the 11 emotes (`view3`, no enemies): each starts its sound (`mod_sound`) and stops it when it ends (`mod_sound_stop` on the tick it ends, 11 of 11); Idle and Jog (loops) ended by the script's move and their sounds stopped | PASS |
| Four games (`four1`): each guest's own Sora and the others in their seat's colours on every screen | FAIL, fixed: the hair and arms were recoloured too (Final and Limit Form's other clothes and hair counted); the mask is now where Valor, Wisdom and Master differ |
| Four games (`four3`), the emotes timed from when all four Soras are in the room: every game shows each other player's emote ("seat N's emote X shown, 1 to 23 ticks in") and ends it when that player's ends ("ended here"); every emote's sound plays in every game at a gain and pan from where that Sora stands (e.g. Cross Arms heard at gain 0.90 pan 0.76 by the host, 0.88 pan 0.0 by guest 2, 0.89 pan 0.19 by guest 3) and stops with it; the host's Relax and guest 1's Jog, cancelled by a move part way, stopped on all four games (Jog's voice line 5106014 stopped 150-151 ticks after it started everywhere); the same voice line in every game | PASS |
| The palettes after the fix (`four3` captures): Purple, Orange and Green Soras with Sora's own hair, face and skin; their faces by the gauges recoloured the same way; the host plain | PASS |
| Two guests' room runs ended with exit code 1: the autoplay's own check (Sora held in the plaza by the test script), not the emotes (their logs show no error) | noted |
| A Drive form on a recoloured seat, Antiform and world outfits | NOT RUN (Antiform and outfits have other layouts: left unrecoloured by design) |
| Two PCs on a real LAN, a real pad | NOT RUN |

## Uncertainty

- The emotes' names and their sounds are a choice made by looking at each motion (MP-009); the game has no emotes. Sounds are those the field's banks hold: the voice bank is the world's (`sound_voice` gives none before a field has read it).
- A form whose texture layout differs from base Sora's (Antiform, Limit Form's KH1 clothes) is recoloured with base Sora's masks where the sizes match; Limit Form was not looked at in a seat colour.
- An emote's sound is checked as the mod's request reaching the field's banks and its stop (the run log); no recording of the mixed sound was made.

## Verdict

PASS at unit, one-game and four-game level on one PC (motion and sound together, the cancel stopping both on every screen, the palettes and faces); a seat Sora in a Drive form, two PCs and a pad NOT RUN.

## Next

A recoloured seat in each Drive form seen in a capture; two PCs on a real LAN.

# T1382 — Party mode: Riku, Kairi and Roxas bodies on Sora's motions

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1382 |
| **Gate** | none moved (presentation only; [rewrite design] for a party the original does not have) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-17: "get riku and kairi models from the game and bind soras attacks and animations onto them ... the 4th party member can be roxas") |
| **Prerequisites** | T1374, T1378, T1380, T1381 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `f96fbee2` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): the body research sheets (bind-pose point sheets of 58 candidate models, texture pages of the Kairi candidates, Sora's battle stance on the three bodies), party runs `h8` to `h12` (three games on one PC) and `h13` to `h23` (four games), the made-face pictures, their logs and captures.

## What changed

1. **Each party seat wears its own body.** Seat 0 (the host) stays Sora; seat 1 is Riku (`P_EH000`, his field model), seat 2 Kairi (`N_EX560`, her pink dress), seat 3 Roxas (`P_EX110`). Kairi has no field player model; `N_EX560` was picked from the installed models by its bind pose and texture pages. Host API 1.7 `players` gains `players_seat(seat)` (SDK `players::set_seat`): the mod tells its game its seat every tick, and each game works out the others' seats from their slots (`party_bodies::seat_of_slot`, the mod's `slot_of` turned round).
2. **Sora's skeleton moves the body** (`test_room/party_bodies.rs`). Both bind poses are lined up (the body scaled to Sora's height); each body joint follows the Sora joints nearest it, by the inverse fourth power of the distance (at most three, shares under 5% dropped), so a joint follows the nearest one almost alone and a skirt between his legs follows both. Each joint then keeps its own distance from its parent (the body's bind pose) and is set toward where it was carried, and each bone is turned on to point at its longest child: a limb whose joints sit apart from Sora's (Kairi's shoulders are higher than his) bends with his arm and never stretches or comes apart. The body is drawn at Sora's size, so Sora's Keyblade sits in its hand; every move, attack, magic and reaction stays Sora's. A body whose every vertex follows one bone (Riku, Roxas) is skinned on the GPU; Kairi's is posed on the CPU.
3. The body is drawn under the Sora's own root, this game's and each other player's, from his shown bones; his Sora parts are hidden under it and shown again when it goes (out of a party). His shadow stays Sora's.
4. **HUD faces.** Each seat's face (`obj/<model>.a.us` `face`) is put among the HUD's sheets: the party gauges that show other players use it (Sora's and Roxas's player faces at 0.62, as before; Riku's member face at its own size), and this game's own gauge wears its body's face (Riku's scaled up 1/0.62), in a Drive form too (the form's face is Sora's in the form's outfit). Kairi has no face in the game files (no `a.us` for `N_EX560`, and no other drawn picture of her as a party member was found): one is drawn from her model at load (`data::model_portrait`, rewrite design): her head and shoulders in the bind pose seen from the front, unlit (texture times vertex colour), drawn at twice the size and halved, fading out below the shoulders, with a dark outline like the drawn faces. `visual::portrait` lays it into Sora's face's shapes (one part per sprite group, covering that group's parts) so his face's animations, the hit flash and the low-HP look, play on it. The mod's party page draws the same picture in the place of Sora's normal face. `Gauge::scale_face` is new. A face changed or added makes the HUD canvas send its sheets again (it knows a sheet by its address, and a freed sheet's address can be taken by another), and a new room's HUD starts the faces over.
5. **Drive forms colour the body** [rewrite design]: a body takes 60% of the way to the form's colour, measured as the form kit model's textures against base Sora's (image by image where both have the same images: Valor's, Wisdom's, Master's, Final's and Limit Form's outfit pages are recoloured, the face and hair are not; else the whole model, Antiform's). Valor comes to about (1.04, 0.70, 0.76) as an sRGB multiplier on the material's base colour. Another player's form is measured against this game's base Sora (his own Drive state may not have built it).
6. **A player's own face picture** [rewrite design, owner's request]: a picture in the mods folder's `party-faces` (named for the body's model, `N_EX560.dds` or `.png`), laid out as Sora's face sheet at a whole multiple of its size, is that body's HUD face in Sora's face sheet's places (his normal, hurt and low-HP faces), before the drawn bust. The owner chose the face of the "Play as Kairi" mod (Eden3ternal, an edited KH2 illustration, no licence): it is kept on the owner's PC only, never in Git or the mod. The mods folder scan leaves `party-faces` out. Host API 1.7 `players_face(seat, out, cap)` (SDK `players::face`) gives a seat's own picture (from the mods' start) or made face (once the field read the faces) to a mod's screens; the multiplayer mod's party page draws it.
7. **Other players' Wisdom shots** (KHC `FighterState::bullets`, `show_bullets`): the party state (format 5) carries up to 12 bullets (serial key, position, direction in 1/32767); the receiving game shows them on the player's Drive state under keys of his slot.

## Checks

| Check | Result |
| --- | --- |
| Release build | PASS |
| `cargo test -p code_mods --locked` (drift test with the SDK included) | PASS (29) |
| `party_bodies` unit test (nearest joints lead, a joint between two legs follows both) | see below |
| Mod: wasm clippy `-D warnings`, host tests | PASS (7) |
| Three games (`h8`): Riku and Kairi drawn with Sora's battle stance and swings, the Keyblade in hand, on all three games | PASS (captures) |
| Three games (`h11`): faces: Riku's on his own gauge and on the others' party gauges; Kairi's gauge shows Sora's face | PASS (captures) |
| Four games (`h13`, `h14`): players dropped while four games loaded on one PC (silent over the mod's 5 s); the mod now waits 20 s | FAIL, then fixed in the mod |
| Four games (`h15`): all four seated; each game drew the other three's bodies (Riku, Kairi, Roxas) | PASS (logs); pictures showed two faults below |
| `h15` pictures: a gauge showed another seat's face after a room change | FAIL, then fixed (canvas sent again, faces started over per HUD) |
| `h15` pictures: Kairi's and Riku's arms stretched to the knees in Sora's field stance, and hands came apart in some swings (joints followed Sora's collarbone, not his arm) | FAIL, then fixed (bone lengths kept); point sheets of the field stance, a swing and a run on all three bodies look whole |
| Four games after the fixes (`h16`): all four seated, every game drew the other three; Riku's and Kairi's arms hang and swing with Sora's; faces match the seats | PASS (captures) |
| A body seen in its bind pose (arms straight out) once on one guest, early in the room (`h16`) | FAIL, then fixed: another player made with this game's Sora's pose of that moment, in a motion this game has no pose for, kept it; before his first known pose he now stands idle (`other_players`). Three games (`h17`): none seen |
| Drive forms: each form model (`P_EX100_BTLF`, `_MAGF`, `_TRIF`, `_ULTF`, `_HTLF`, `_KH1F`) has Sora's 228 bones, so a body follows a form's motions | PASS (bone counts); a form's outfit is not shown on a body |
| Kairi's made face: bust pictures of Kairi, Sora and Riku from their models, and Kairi's beside Sora's drawn face at the same size (head matched to his) | PASS (pictures) |
| Four games (`h20`): the mod stopped at start: reading Kairi's model in wasm spawned texture-decode threads | FAIL, then fixed (`model_inspection_textures` decodes on one thread in wasm) |
| Four games (`h21`, `h23`): Kairi's face on the party gauges of the other games and on her own player's gauge; hit/low-HP colours untested | PASS (captures); `h22` left the title before the guests joined (harness timing) |
| `cargo clippy --no-deps` on data, main, visual (my files clean; older findings in worlds.rs, boss.rs, reaction_command.rs, world_map/made.rs remain) | PASS for this change |
| Three games through a form (`h26`): a player's own body took Valor's colour; the others' bodies did not (their Drive state has no base kit), and the player's gauge showed Sora's Valor face | FAIL, then fixed |
| Three games through a form (`h27`): each game coloured its own body and the other players' bodies for Valor and back on the revert; gauges kept the bodies' faces | PASS (logs `party_body_tint`, captures) |
| Party state round trip with a bullet (`a_state_survives_its_bytes`) | PASS |
| Three games into Wisdom (`h28`): others' forms shown; no player fired a shot in the soak, so no bullet was carried | NOT RUN (bullets) |
| Two games, the guest on the magic tour in Wisdom (`h31`, host soak 4000 ticks): the host showed the guest's shots 10 times (`other_player_bullets`, slot 1); captures show the guest's spells by the host | PASS (events); the shot itself not picked out in a capture |
| Three games with the owner's Kairi picture (`h29`): her face on the party page, on her own gauge and on the others' party gauges | PASS (captures); the mods folder listed `party-faces` as a broken mod, now left out |
| `cargo test -p code_mods` (drift test with `players_face`) | PASS (29) |
| A player still loading (`h32`, three games): his name is no longer left in the air from the world map (`h29` host capture 1 had "Guest_Riku" floating by Kairi while Riku was away); now only "(away)" by the gauges until he arrives | PASS |
| Two PCs on a real LAN | NOT RUN |

## Uncertainty and open items

- The fit is by eye: joints matched by distance alone, bone lengths the body's own. A bone's twist comes from the Sora bones it follows. No reference exists; the original has no such retarget.
- A Drive form's outfit is not shown on a body: the body takes the form's colour only (the form's own model is Sora's, under the body). Wisdom, Master, Final, Limit and Antiform colours were measured, not seen in a run.
- The first-person camera (T183) hides Sora's parts, not the body.
- Kairi's HUD face is made, not the game's, unless the player puts a picture in `party-faces`: the made one is one picture for every look.

## Verdict

PASS at build, unit, point-sheet and four-game run level on one PC; real LAN NOT RUN.

## Next task

Drive forms on the bodies; a run on two PCs.

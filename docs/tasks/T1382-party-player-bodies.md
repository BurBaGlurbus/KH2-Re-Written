# T1382 — Party mode: Riku, Kairi and Roxas bodies on Sora's motions

- **ID:** T1382
- **Gate:** none moved (presentation only; [rewrite design] for a party the original does not have)
- **Owner:** Claude (project thread; the owner's order, 2026-12-17: "get riku and kairi models from the game and bind soras attacks and animations onto them ... the 4th party member can be roxas")
- **Prerequisites:** T1374, T1378, T1380, T1381
- **Build/source identity:** installed Steam KH2FM PC build, selected-source validated at each run; local `main` `f96fbee2` with other threads' uncommitted work (not part of this change).

Private evidence (private storage outside the checkout): the body research sheets (bind-pose point sheets of 58 candidate models, texture pages of the Kairi candidates, Sora's battle stance on the three bodies), party runs `h8` to `h12` (three games on one PC) and `h13` to `h16` (four games), their logs and captures.

## What changed

1. **Each party seat wears its own body.** Seat 0 (the host) stays Sora; seat 1 is Riku (`P_EH000`, his field model), seat 2 Kairi (`N_EX560`, her pink dress), seat 3 Roxas (`P_EX110`). Kairi has no field player model; `N_EX560` was picked from the installed models by its bind pose and texture pages. Host API 1.7 `players` gains `players_seat(seat)` (SDK `players::set_seat`): the mod tells its game its seat every tick, and each game works out the others' seats from their slots (`party_bodies::seat_of_slot`, the mod's `slot_of` turned round).
2. **Sora's skeleton moves the body** (`test_room/party_bodies.rs`). Both bind poses are lined up (the body scaled to Sora's height); each body joint follows the Sora joints nearest it, by the inverse fourth power of the distance (at most three, shares under 5% dropped), so a joint follows the nearest one almost alone and a skirt between his legs follows both. Each joint then keeps its own distance from its parent (the body's bind pose) and is set toward where it was carried, and each bone is turned on to point at its longest child: a limb whose joints sit apart from Sora's (Kairi's shoulders are higher than his) bends with his arm and never stretches or comes apart. The body is drawn at Sora's size, so Sora's Keyblade sits in its hand; every move, attack, magic and reaction stays Sora's. A body whose every vertex follows one bone (Riku, Roxas) is skinned on the GPU; Kairi's is posed on the CPU.
3. The body is drawn under the Sora's own root, this game's and each other player's, from his shown bones; his Sora parts are hidden under it and shown again when it goes (out of a party). His shadow stays Sora's.
4. **HUD faces.** Each seat's face (`obj/<model>.a.us` `face`) is put among the HUD's sheets: the party gauges that show other players use it (Sora's and Roxas's player faces at 0.62, as before; Riku's member face at its own size), and this game's own gauge wears its body's face (Riku's scaled up 1/0.62) while no Drive form shows its own. Kairi has no face in the game files: Sora's stands in. `Gauge::scale_face` is new. A face changed or added makes the HUD canvas send its sheets again (it knows a sheet by its address, and a freed sheet's address can be taken by another), and a new room's HUD starts the faces over.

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
| Two PCs on a real LAN | NOT RUN |

## Uncertainty and open items

- The fit is by eye: joints matched by distance alone, bone lengths the body's own. A bone's twist comes from the Sora bones it follows. No reference exists; the original has no such retarget.
- A Drive form's outfit is not shown on a body (the body moves with the form; the form's own model is Sora's, under the body).
- The first-person camera (T183) hides Sora's parts, not the body.
- Kairi has no HUD face of her own.

## Verdict

PASS at build, unit, point-sheet and four-game run level on one PC; real LAN NOT RUN.

## Next task

Drive forms on the bodies; a run on two PCs.

# T1291: the capture form and the Gambler's dice and card (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #61 (enemy script services left as recorded-only stubs). |
| **Owner** | issues pass 2026-12-14. |
| **Prerequisites** | T133, T719 (worn bodies), T1145. |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02). Local `main` at `0ff3dcc1` plus this change. |

## Why

Luxord (B_EX150, B_EX150_LV99) and the Gambler Nobody (M_EX950) turn Sora
into a die or a card. Their scripts call `player_capture_form` (1:242),
`player_capture_form_end` (1:243), `player_can_capture_form` (1:355),
`player_dice` / `dice_set_spec` (6:27 / 6:28) and `player_card` /
`card_set_spec` (6:29 / 6:30). All seven were recorded only, so nothing
happened to Sora, the Gambler's check always said no, and `player_get_form`
(6:2) always read 0.

## What the executable does

- 1:242 FUN_14042fe80 → FUN_14040cd00: a form task of form 0xc
  (FUN_14040caa0) with the script's word as the object, an objentry id
  (Luxord passes 0x602, `M_EX950_DICE`); 0 takes the place's own
  (FUN_140405190(0xc): memt member slot 15). A running form task is ended
  first. 1:243 starts the task again with the form before the capture
  (DAT_1409acdd4) and object 0.
- 1:355 FUN_14040ccd0: 1 when no form task runs (DAT_142ae9fa8) and the
  summon state FUN_1403de250 (DAT_142a24edc) is 0.
- 6:2 FUN_14053dc10: the player object's +0xde0, its class kind; the
  capture's object is form 0xc.
- 6:28 FUN_14053dc70 stores four numbers (DAT_142b59378, DAT_140787ad8,
  DAT_140787a00, DAT_140787a04); 6:30 → FUN_14053b7a0 stores seven (+0xae0,
  +0xae4, +0xbc8, +0xae8, +0xaec, +0xaf0, +0xaf4).
- 6:27 FUN_14053dc30 / 6:29 FUN_14053dc50: the old mode's exit, then
  `Ts::ACTION_DICE` (0x2b) or `Ts::ACTION_CARD` (0x2e), sampler timer
  +0xba8 cleared.
- DICE (vtable 0x1405cd1d8): enter FUN_14053b770 turn = number 1, jump
  height = number 2; exit FUN_14053b580 puts them back from the movement
  record; move FUN_14053b520 = request × number 0; Jump press FUN_14053b6f0
  = the ground jump (FUN_1404222e0 → FUN_1403cbb00, whose fourth word is
  the horizontal speed) with that speed × number 3, then DICEJUMP (0x2c,
  vtable 0x1405cd230), whose Jump slot FUN_1404092b0 is empty.
- CARD (vtable 0x1405cd2e8): enter FUN_14053b8d0 walk / run / turn = the
  first three numbers, velocity zeroed, +0xd10 bit 12; jump slots and Jump
  press empty; move FUN_14053b7f0 = FUN_1403b7ad0 with inertia +0xae8 and
  drag 1 − +0xaec, then FUN_140540470 holds the card +0xaf0 above the floor,
  moving at most +0xaf4 a tick.

## What changed

- `test_room::capture_form` (new): answers the six requests. The capture
  wears the named object through the outfit path (`drive_room::set_outfit`,
  which ends a Drive form first) and the end wears back what was worn
  before. The dice and card numbers go to Sora's speeds once the worn kit
  is in, and back to its record on a mode change or the end.
  `can_capture` and `player_form` feed the scripts' host facts.
- `enemy_script`: the six requests are passed on with their words
  (`ScriptReports::player_body`); `HostFacts` carries `can_capture_form` and
  `player_form`, read by 1:355 and 6:2.
- `player::gambler` (new): the two modes. The controller scales the ground
  request by DICE's number, gives DICE's Jump press its speed scale and no
  Aerial Dodge in the air, leaves CARD without a jump, and eases CARD's move
  with its own inertia and drag.
- `drive_room::build`: a worn body whose WENT set is outside the table (the
  die and the card) names its Keyblade from base Sora's set; its empty wmst
  row leaves it unattached.

## Evidence

- Run `lux7` (private, `kh2-issues-out/pass-20261214/runs`), eh14
  (`issues-eh14-luxord.json`, programs 101/58), `--boss-fight --autoplay`,
  5000 frames. Luxord's script set the dice numbers
  `[0, 0.0873, 40, 3.5]` and asked for object 1538 (0x602) at tick 297 and
  DICE at 298; the die was worn at 315 (`outfit_on`). The autoplay's Jump
  at 560 made a hop with no walk before it. Screenshot `lux5/test-room-05`
  shows the die on the floor and on the HUD face.
- `cargo test -p player --lib gambler`: 1 passed.
- `cargo build -p main --release`: PASS. rustfmt on the touched files: PASS.

## Uncertainty

- [U] The card's hover (FUN_140540470) is not carried out; the card keeps
  Sora's fall. The card was not reached in the run (Luxord calls it later
  in the fight).
- [U] DICEBLOW (0x2d), motion 7 and the landing motions 8..11
  (FUN_140422520) are not played; what +0xd10 bit 12 and +0x120 bit 27 gate
  is not traced.
- [I] The form task is taken to run while a capture lasts or a Drive
  change is in flight; whether it also runs for a whole Drive form was not
  traced.
- Luxord did not end the capture in 5000 frames of autoplay; the script's
  path to 1:243 was not followed.

## Verdict

PASS at build, unit and unattended-run level for the capture and DICE; the
card, the capture's end and a hand check NOT RUN.

## Next

The card's hover, DICEBLOW and its motions, and the path by which Luxord
ends the capture.

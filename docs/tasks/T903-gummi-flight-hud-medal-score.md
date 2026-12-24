# T903 — Gummi flight HUD: the medal gauge and the score (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T903 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (Gummi thread, 2026-11-26) |
| **Prerequisites** | T902 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/gummi-900` |

Private evidence, in `%LOCALAPPDATA%\KH2FinalRewrite\research\gummi-20261126\out\`:
- `hud\` holds the HUD task and the gauges:
  - the HUD task FUN_140211970 / FUN_1402119f0, its set-up FUN_140211a80, and the classes' vtables (`index.txt`);
  - gb::MENU_MEDAL: FUN_140233eb0, FUN_1402341c0;
  - gb::MENU_SCORE: FUN_140234e50, FUN_140235030;
  - gb::MENU_GAUGE: FUN_140235a10, FUN_140236360, FUN_140235cd0.
- `spr\` holds gb::SPRITE and its player's getters:
  - gb::SPRITE: FUN_1401f3460 / 33d0 / 39c0 / 3a10 / 3a20 / 3a30 / 3a50 / 3b30 / 3d60 / 3dd0 / 3f10 / 3f50 / 38f0;
  - the player's getters: FUN_140192de0 / e00 / e40 / e60 / bb0, FUN_140193820, FUN_1401931b0.
- `g904b.txt`: the HUD constants.

Run: `%USERPROFILE%\kh2-issues-out\gummi-20261126\g904*` (route 1-1, captures 120 / 330 / 1210 / 4000).

## What the original does

- **The HUD.** FUN_140211a80 sets up nine HUD objects, and the task FUN_140211970 updates them each frame. Their classes are MEDAL, SCORE, GAUGE, ITEM, RANK, SWORDCOMBO, RESULT, ITEMLIST and ADVICE (each object's destructor sits in its class's vtable).
- **Sprites.** Each part is a gb::SPRITE: FUN_1401f3460(sys, SEQD, group) on `gumibattle/sprite/<lang>/sprite.bar`.
  - FUN_1401f33d0 adds to the sprite's place; FUN_1401f3f10 sets it.
  - FUN_1401f39c0 reads the player's animated context.
  - FUN_1401f3a50 reads the group's +0x10 / +0x14, FUN_1401f3a20 its +0x1c, FUN_1401f3a30 its +0x20.
  - FUN_1401f3f50 turns the sprite; FUN_1401f3d60 sets the colour (1, 1, 1, a).
  - FUN_1401f3dd0 sets a group and clears the ended bit. FUN_1401f3b30 is true while the group has not ended; the HUD then switches to the loop group.
- **MENU_MEDAL** (FUN_1402341c0):
  - the frame is SEQD 8, group 0x32 then 0x33, shifted −85;
  - nine pips turned −40° apart, lit (0xb) for each of the tens, else 0xc;
  - the value's picture is SEQD 0, group 2 + 3·(value − 1), or 3 + … once the value rose since the last hit. There is none at value 0 with no tens, nor at 30 not risen;
  - two value digits (0x19 + digit) at the frame group's anchor;
  - up to four destroyed digits (groups 0..9, the result's +6) from anchor + pitch.
- **MENU_SCORE** (FUN_140235030):
  - the frame is 0x4a then 0x4b, shifted −85;
  - seven digits, groups 0x34 for 0, the last digit 0x35 + 2d, the others 0x34 + 2d;
  - an eighth digit is made past 9,999,999. It goes first, and the others then close up by 2.
- **The dimming.** Both gauges lose 0.05 of alpha a tick, down to 0.3, while the ship's field place is x < −20 and y < −70 (the top-left corner). They gain it back once it leaves.

## Changes

- New `visual::gummi_hud::FlightHud` (medal gauge and score) on `sprite_player::Sprites`, one list per SEQD.
- `sprite_player::Sprite` gets `rotation` (FUN_140193820), passed into the draw's modifiers.
- New `gummi_flight::hud`:
  - loads `gumibattle/sprite/us/sprite.bar`;
  - steps the HUD after each flight tick, with the medal value, tens and risen flag, the destroyed count, the score and the ship's offset;
  - lays it on the 2D layer, uploading each image's sheet once.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p visual -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| Route 1-1 autoplay (`g904`), captures 330 and 1210 | PASS: the medal gauge and the score show at the top left, dimmed (the autoplay ship sits in that corner). At 330 the score reads 240 and destroyed 1. At 1210, after the first ship hit, the score reads 1221 with its last digit in the hit digit's red set, and destroyed 3 |
| Pips and value picture with a medal value above 0 | PARTIAL: at 4000 the gauge reads value 01, score 1881 and destroyed 5. The HUD is at 0.3 alpha (the ship is in the corner) and an enemy model covers the gauge, so the pips and the picture cannot be judged in that capture |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [U] Not built:
  - MENU_GAUGE (the HP; its bars draw through their own callbacks, LAB_1402358a0);
  - MENU_RANK, MENU_ITEM (the pick-up window), MENU_SWORDCOMBO, MENU_ITEMLIST, MENU_ADVICE;
  - the goal task's HUD;
  - the HUD's close (state 3: FUN_1401f38f0 fades every part over 20 ticks).
- [I] The parts are laid each frame after the sprites step, from the frame's context as the step leaves it. The exe's order within its own frame (update, then set places, then draw) is taken to be the same.
- [I] The images come from the remaster's replacement pictures by image number, as the world map's result panel loads them.

## Verdict

PASS for the slice.

## Next

#142: MENU_GAUGE (HP), then MENU_ITEM / MENU_RANK.

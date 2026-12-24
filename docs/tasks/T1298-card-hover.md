# T1298 — Luxord's card hovers above the floor (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1298 |
| **Gate** | G-BOSS, no gate advanced |
| **Owner** | Claude (issues pass 2026-12-14, round 3) |
| **Prerequisites** | T1291 (the capture form, dice and card), T1294 (its time) |
| **Build/source identity** | Steam KH2FM, build 15194255; rewrite on local `main` |

Private evidence (outside the checkout): the issues pass's research folder `out\g91` (FUN_1403b7ad0, FUN_14053b520) and the earlier decompiles of FUN_14053b7f0 and FUN_140540470. The run log is in the pass's run folder (`lux20`).

## Found

- CARD's move (`Ts::ACTION_CARD` slot +0x40, FUN_14053b7f0) eases the request through FUN_1403b7ad0. The step's result is the eased velocity × the step, so it is a displacement. FUN_140540470 then sets that displacement's vertical part.
- FUN_140540470 casts a floor ray from 200 above the feet (DAT_140601298) to 10200 below them (DAT_1406012a0). It uses the floor collision of +0x740 bits 3..6. The height above the floor counts as 10000 (DAT_1405b22e4) when nothing is hit.
- When that height is more than `dt × rate + 10` (DAT_140623b58) off the card spec's sixth number (+0xaf0), the vertical move is `dt × rate` (+0xaf4) toward it. Otherwise it is 0.
- Luxord's script (B_EX150, 6:30) gives the spec 4, 8, 0.069813, 0.95, 0.03, 50, 3 (walk, run, turn, inertia, 1 − drag, height, rate): the height is 50 and the rate 3. Sampled every second frame, the card climbs 6 a step and stops inside the band at 36 above the floor.

- DICEBLOW (0x2d, vtable 0x1405cd288) is mode 4 with the die's exits. Its flight (FUN_140422780), land (FUN_140422700) and Jump press (FUN_1403cb9f0) are mode 4's. Its jump slots (FUN_14053b5d0, FUN_14053b660) go on in DICEJUMP, and its +0x30 slot goes back to DICE. FUN_140422520, DICE's +0x38 slot, is the ground mode's idle picker, so motions 8..11 are the idle's. The rewrite keeps the Gambler's mode beside the action. A blown die therefore flies and lands as mode 4 and keeps the die's moves afterwards [I]. DICE's enter (FUN_14053b770) and leave (FUN_14053b580) are the jump and turn numbers that `capture_form::keep` already writes and restores.

## Changes

- `player::gambler::Mode::Card` keeps the height and the rate. `Mode::hover_step` is FUN_140540470's vertical move, with the ray constants as named consts.
- The ground move adds the hover to the sampled step's vertical part and moves the body by it while CARD holds.
- A hovering card is solved as a body in the air that never lands. The tick after the card ends, the body is solved once more (`Player::card_hovered`), so a card left above the floor drops from there.
- `capture_form` passes the spec's sixth and seventh numbers.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --release --locked` | PASS |
| `rustfmt --check` on the touched files | PASS |
| `cargo test -p player --lib gambler` (the mode's test, now with the hover's steps) | PASS |
| `lux20`: eh14, `--boss-fight --autoplay`, Sora HP 999, `KH2RW_RC_PRESS=*`, 2100 frames | PASS. Card at 1721 during an air attack; it falls and lands at 1774 on the floor (y −25.9), then rises to y 10.1 by 1800 (36 above the floor) and holds. The capture at 1800 shows the card standing clear of the floor. |

## Uncertainty

- [I] Which solver flags CARD's mode sets was not traced. The rewrite solves the hovering card as an airborne body because a ground solve would hold it on the floor.
- [U] The card's end and a hand-played fight are still NOT RUN. The tour's camp visits hold the field from 1810.

## Verdict

PASS at build and unattended-run level. A comparison with the game is NOT RUN.

## Next

#61: a hand-played Luxord fight. The card's end comes by the same `capture_form::end` as the die's (run in T1294). The autoplay without camp visits (`lux21`, `KH2RW_TOUR_RC_SHAPE=1`) did not reach the card.

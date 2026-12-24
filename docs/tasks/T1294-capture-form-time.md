# T1294: the capture form's time (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #61 (enemy scripts: Luxord B_EX150, the Gambler M_EX950) |
| **Owner** | issues pass 2026-12-14 |
| **Prerequisites** | T1291 (the capture form, dice and card) |
| **Build/source identity** | local main after 6385ab58; KH2FM Steam PC exe, selected source validated at every run |

## Why

T1291 put Sora in Luxord's die but nothing ended it. Luxord's opening die (his `battle_start` act) lasted the whole fight in every run.

## What the executable does

- FUN_140405030 (YS::SORA's constructor) with +0xde0 = 0xc, the capture's body, runs FUN_1403c2740(gauge, 2, −1). The Drive gauge goes to mode 2 (form) with two bars of form time (2 × SSTM +0x68, 1200). The gauge's level is untouched. For any other body it sets mode 1 (or 3 with a summon).
- FUN_1403a92c0 drains that time each frame, as for a Drive Form: halved out of battle, × Form Boost.
- FUN_140404a40 / FUN_140405320: at time 0 with +0xde0 = 0xc, once the Revert command (FUN_1403b68b0(5)) passes the press test FUN_1403ba070 and FUN_140401d60 gives it a state below 4, FUN_14040cd40 starts the form task with the form before the capture. This is the same as 1:243.
- Luxord's script has its own path as well. `battle_start` (VM 15236) makes Sora a die and starts a thread (2:20 at 15251 → 15260). The thread waits until the stage routine 3877 (from 1 − the ratio of gauge 1, Luxord's: 0.25 / 0.75 / 0.9833) is above 0. It then runs 12089, which ends the capture (1:243) once Sora is not invulnerable (1:225). His `atk_final` act (11801) also ends with 12089.

## What changed

- `player::drive::Gauge::enter_capture`: FUN_1403c2740(2, −1).
- `test_room::capture_form`: the capture enters it. A new `tick` drains it each frame (`drain_frame`) and ends the capture at 0 once `can_command` holds, so a hop holds the end off. Every end (`end`) puts the gauge back in Drive mode (`leave_form`).
- `room_simulate` calls `capture_form::tick` right after `drive_room::tick`, with the same battle test (`room_music::battle_target`, or battle style 2). A first version called it from `enemy_battle::tick`, which does not run every field frame, so the card's time barely moved (`lux14`); it was moved there.

## Evidence

- Private research: the decodes `kh2-issues-out/pass-20261214/tmpex/B_EX150.vm.txt` and `M_EX950.vm.txt` (made by `tools/bdvm.py`, which steps opcodes as `game/enemy/src/script.rs` does) and the decompiles in research `issues-pass-20261214/out/g63`..`g72`.
- Run `lux11` (eh14, `--boss-fight --autoplay`, 2400 frames, Sora HP 999): the die is worn at 297. `capture_form_end` comes at 1577 with `"why":"time"`, and the body is back at 1611. The capture at 1700 shows Sora in his own body before Luxord's cards.
- Runs `lux8`..`lux10` used a temporary trace build, not committed. They showed 1:225 was never reached and Luxord's gauge 1 never fell below 99.99 in the unattended fight, so his own end thread never ran.
- Runs `lux12`..`lux17` (the same fight with `KH2RW_RC_PRESS=*`): Luxord makes Sora a card at 1720 (object 1537 worn at 1745). A trace build (`lux16`) showed the card's time running at 1 per field frame in battle (1179 at 1740, 1026 at 2580). The tour's own camp visits (1810-2496, 2600-3446, from 3490) hold the field, so the card's time had not run out by 4400; the card's end was NOT RUN.
- `cargo build -p main --release --locked`: PASS. rustfmt on the touched files: PASS.

## Uncertainty

- [U] FUN_140401d60's state test of the Revert command (< 4) is left out; `can_command` stands in for the press test.
- [I] A capture taken from a Drive Form wears back the outfit before it (T1291), not the Drive Form with its refilled time (FUN_14040cf20 → FUN_1403c17c0).
- The card's hover, DICEBLOW and the dice's landing motions are still open (T1291).

## Verdict

PASS at build and unattended-run level for the die's time running out. The card's end and a hand check against the game are NOT RUN.

## Next

The card (Luxord's "Begin Game" loss, M_EX950 9496) and its hover, then a hand-played fight.

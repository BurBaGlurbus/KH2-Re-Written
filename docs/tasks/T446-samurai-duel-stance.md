# T446 — The Samurai's Duel Stance: where it comes from, tour aids to reach it

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("Samurai Duel
Stance"); follows T445. Gate: combat and HUD (P19/P20 work); no gameplay gate moves.
Prerequisites: T211, T439–T441. Build: local `main` at `26985c9` plus this change, built in a
private clone; package 0.1.2, Rust 1.99.0 Windows MSVC, release for the runs. Source: the selected
Steam KH2FM build 15194255, validated at each run; the install was only read. The script listing
and T440's motion inventory; no new decompiles; no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`lst/M_EX910.lst`,
`out/inventory3.txt`, runs `samG1`, `samG2`, `samF1`..`samF7`).

## What the data and the script do

The Samurai (M_EX910, type 4): Duel Stance (301) is a REACTION shape in collision group 13 (radius
500, height 150, 15 forward of the origin). Motion ranges of kind 4 turn group 13 on in slots 140
and 221 (whole motion) and 232, 234, 236 and 238 (from frame 48); capture 252 opens Sora's range
26 for 301.

- His `form` act turns to a random heading, plays slot W4388 (from `231 + W4392`), then 242 or
  241, then starts slot W4388 + 1 and steps W4388 by 2, back to 231 past 238: the even stance
  slots 232..238 come every other time. While that stance plays, `form` starts `atk_stab` as
  soon as the horizontal distance to his target falls below 1.2 × his AI word +48. His set-up
  (L6789 at init) writes 450 there and 650 to +52.
- Slot 140 is a reflect reaction (140..150, `is_reflect_motion`): the motion an enemy plays
  when Sora's Guard repels its attack. The room already plays an attack's ATKP reflect motion
  (`brain.reflect`). No script plays slot 221.

## Changes

| Change | Where |
|---|---|
| Tour aids [tour setup]: `KH2RW_TOUR_GUARD=<n>` (Sora guards every n ticks), `KH2RW_TOUR_KEEP=<d>` (Sora is put back to d from the nearest script actor when farther), `KH2RW_TOUR_TAP_ATTACK` also in roster runs (a large n keeps Sora from attacking) | `test_room/enemy_battle_tour.rs`, `test_room.rs` |

## Runs

Roster runs of M_EX910 with `KH2RW_TOUR_ACTS=form` (or attacks) and a group-13 probe
(not kept).

| Run | Result |
|---|---|
| `samG1` (guard every 12 ticks) | no guard contact; the Samurai died in the slot |
| `samF1`, `samF2` (form forced, Sora attacking) | the stance slot never played: Sora was close and `form` went straight to `atk_stab` |
| `samF3` (Sora holding back) | stance slots 232, 234, 236 and 238 played and group 13 came on 47 ticks in, as the data says; Sora was 840–1,100 away, out of the shape |
| `samF5`, `samF6`, `samF7` (Sora kept at 450, 525, 545) | `atk_stab` each time, at measured distances up to 573 |
| `samG2` (guard every 6 ticks, Sora kept at 220, attacks forced) | no guard contact in the slot |

No run offered Duel Stance.

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,344 tests (tour aids only) |

## Uncertainty

- Nothing was compared with the installed game running.
- The stab came at distances above 1.2 × 450 = 540: the distance the script measures (its
  target's position) or the word it reads may differ from the room's [U]. The installed game was
  not watched to see where the prompt appears.
- The reflect route (slot 140 after a guard) was not reached: no Samurai attack met Sora's Guard
  in the runs [U].

## Verdict

PARTIAL. Where Duel Stance comes from is traced and its group turns on in the room. No run
offered it.

Next: Groundshaker's Leap.

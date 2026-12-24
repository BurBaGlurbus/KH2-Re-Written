# T1399: Lingering Will's Fall (722) and Escape (723) checked against the exe (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (boss reaction commands traced but never taken in a fight). |
| **Owner** | #190 thread 2026-12-19, through the project's coordinator. |
| **Prerequisites** | T1095 (his arrow opens his deck), T1398. |
| **Build/source identity** | local main at ee43beb5 (worktree `wt/issue-190`); the installed Steam KH2FM PC packages, selected source validated at each run. The install was only read. |

## Question

T1095 left the follow-up of Lingering Will's deck commands unchecked. Do Sora's and Will's motions after Fall (722) and
Escape (723) follow the exe?

## What the exe and the data say

- His arrow (`B_EX420` hit callback of attack 1953) captures Sora only when Sora is the player, not invincible, not in a
  captured motion (`obj_motion_is_capture`, 1:101) and Will's own capture flag (his W0) is clear. It holds Sora in slot
  252 (126 frames), queues motion 0 on Sora for after it, and plays 212 on Will (act `cap_arrow`, which only waits for
  212 to end).
- The deck shows four rows of the empty command 103 first, then three of 722 and one of 723, in a slot that moves.
- Both commands' rows have action 0 and camera 0 (`cmd` +0x25, +0x1d): taking either does nothing to Sora's action
  itself and only runs Will's command callback.
  - 722: attack 2029 (reaction 4, knockback 15 up and 0 along) is placed at Sora's bone 0x4001 plus a random 10-unit
    offset, struck at him for 4 frames, with effect 16 bound on him. In the exe a reaction-4 hit on the player goes
    through FUN_1403d2fe0 case 4, a blow (decompiled privately). No capture gate in that path stops it; the blow
    replaces the captured motion. Will plays nothing new.
  - 723: `mission_information` 21626, and his deck flag (W4) is cleared. His deck thread then ends effect 15's loop,
    binds effect 17 on Sora, clears W0 and frees its target. Nothing is done to Sora's motion: the hold plays out, then
    the queued motion 0.
- Motion start in the exe (FUN_1403c8a40) writes +0x18c anew: bit 14 only for a captured motion. Once Sora is back
  in motion 0, `obj_motion_is_capture` on him reads 0.

## Finding

The rewrite played 722 and 723 as above, but after an Escape taken during the hold the next arrow never captured Sora
again: Sora's stand-in kept bit 14 on while he stood in the motion the host put him back in. Its end-hold
(`capture_held`, which keeps the captured motion's end for scripts polling `motion_is_end`) took the idle slot as the
slot to hold, and bit 14 followed that hold.

## Change

- `enemy::sysobj::Sysobj::capture_ended_slot`: the slot of the captured motion that played out last.
- `World` (Sora's stand-in): bit 14 stays on after a capture only while the host still shows him in that captured slot
  (a host-looped captured clip, as F_TT110's ride); the end-hold itself is unchanged.
- [Tour aid] `KH2RW_TOUR_DECK_PICK=<command>`: the unattended enemy tour puts the deck cursor on that command's row
  only.

## Steps

Area-enemies combat tour on a private test-room config for dc07 (programs 0 / 73),
`KH2RW_TOUR_ACT_SWEEP=150 KH2RW_TOUR_ACTS=atk_bow_single,atk_bow_fire KH2RW_TOUR_SORA_HP=999`.

| Run | Aid | What happened |
|---|---|---|
| wl1 (1000 ticks) | deck row 0 | arrow 414, capture 252 at 415; 722 at 521, 541, 561: each strikes 2029, Sora blown (blow motions, effect 16 on him, rising each time), 723 at 581: effect 15 loop ends, effect 17 on him, deck gone; Sora lands at 601 |
| wl2 (800 ticks, before the change) | `DECK_PICK=723` | 723 at 521 during the hold: effect 17, the hold plays to frame 125, Idle at 540; the next arrow at 718 hits but does not capture |
| wl3 (1000 ticks, with the change) | `DECK_PICK=723` | as wl2 to 540; the arrow at 718 captures him again (719), 723 at 821, Idle at 844 |

## Checks

- `cargo fmt --all`: my files clean (the pre-existing `test_room/summon.rs` diff left out).
- `cargo clippy -p enemy -p main --no-deps --all-targets --locked -- -D warnings`: `enemy` clean; `main` fails only on
  the three pre-existing lints in files this change does not touch (`boss.rs:59`, `reaction_command.rs:566`,
  `world_map/made.rs:222`).
- Tests: NOT RUN (the kept tests do not cover this).
- Compared with the installed game running: NOT RUN.

## Uncertainty

- Whether the exe lets a deck row be picked while Sora is blown (the tour picks every 20 ticks; the rows carry flag
  0x100, which range 14 of his blow motions allows from frame 8) was not checked in a running game.
- The height Sora reaches after three Falls in a row (about 240 units) follows from three blows of 15 up each; not
  compared with the game.
- What `mission_information` 21626 shows was not looked at.

## Verdict

PASS for the check: 722's blow and 723's end of the deck follow the exe's code paths; the capture bit after a hold now
clears as in the exe (run wl3).

## Next

Final Xemnas: the rest of Riku's commands.

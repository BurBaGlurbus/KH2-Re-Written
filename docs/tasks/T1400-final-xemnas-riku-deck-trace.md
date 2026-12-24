# T1400: Final Xemnas, Riku's side: Attack, Dark Aura and Rescue traced (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (boss reaction commands traced but never taken in a fight). |
| **Owner** | #190 thread 2026-12-19, through the project's coordinator. |
| **Prerequisites** | T382 (final Xemnas's two copies), T444 / T1060 (the laser crowd, Riku's Reflect 651). |
| **Build/source identity** | local main at ee43beb5 plus T1396-T1399 (worktree `wt/issue-190`); the installed Steam KH2FM PC packages, selected source validated at each run. The install was only read. No code change. |

## Question

T444 and T1060 made the laser crowd's Reflect commands work; "the rest of Riku's side" stayed open. Which commands are
they, how does the exe offer them, and can the room offer and take them?

## What the script, the data and the exe say

- `B_EX170_LAST`'s command callback (TR11) handles 635 Reversal, 650 / 651 Reflect (done), 652 Attack, 653 Dark Aura,
  654 Rescue and 665 Block.
- The dark phase: act `atk_dark` ends in `dark`, which shouts `rc_invitation_to_dark2`. That act holds Riku (attached
  to Xemnas, captured into 259) and Sora (captured into 259), then, once that hold ends ("riku detach"):
  - frees Riku and calls `obj_set_special_command(Riku, 12)` (10:6, FUN_140536540 -> FUN_1403db140(Riku, 12)): the
    command menu takes sheet mode 12 with Riku's archive `comd` art (decompiled privately);
  - makes a P_EX100_LAST object appear and follow Sora's place and facing;
  - holds Sora in capture 264 (range 26 sets his state to 657) and, every tick, puts him in 265 while Riku plays motion
    197, 266 while Riku plays 198, 264 otherwise (each time Sora's capture token is still its own).
- FUN_1404060e0 case 12 builds mode 12's deck from the exe table at 0x1405cc4d8 (read from the installed exe), rows
  (command, selector) with Riku as their target: Jump (454) on selector 1, Dark Aura (653) on 3, Attack (652) on 4.
  It is a list deck like King Mickey's (mode 1): each row is taken by its button.
- 652 and 653 (chain 657, flag 0x40: they need Sora's state 657) set Riku's request to motion 197 or 198 when he is
  free (TR11 -> L9348). 654 Rescue (also chain 657) is offered by a REACTION shape on Xemnas, group 7 (radius 200,
  height 400).
- 635 Reversal chains from Sora's captures 252 / 253 (range 26, from frame 30), and 665 Block from range 20 of capture
  258 (frames 454..478); both belong to other parts of the fight (`rc_air_fight`, `atk_shield`).

## Runs

Area-enemies combat tour on a private test-room config for eh20 (programs 0 / 74, both Xemnas copies),
`KH2RW_TOUR_SORA_HP=999`.

| Run | Aids | What happened |
|---|---|---|
| xd1 (1500 ticks) | `ACT_SWEEP=400 ACTS=atk_dark` on both copies | the invitation starts at 820 on both copies; the second copy faults at word 1528 (a tour artifact: it is not meant to run that act) |
| xd2 (2000 ticks) | same, `ACT_ACTOR=1` | invitation at 420, captures 261 and 259; Sora held in 264 from 998 to the end; no reaction command offered |
| xd3 (1200 ticks) | same, `RC_SHAPE=654`, temporary trace of the capture services | the 264 hold is captured again every tick (the script's own loop: the token matches, so it recaptures); Sora's stand-in placed each tick, falling to y = -1000 from about 1300; no offer |

## Why it is not offered here

- Mode 12 is not built: trap 10:6 is a stub in the rewrite, and the room builds other sheet modes (Mickey's 1, the
  summons' 4 and 5, the Light Cycle's 9, the sidecar's 0xb) but not 12. So Attack and Dark Aura never show.
- Riku is the party member's stand-in in these scripts: the attach, the capture into 259, motions 197 / 198 and the
  hooks the script puts on him do not reach the drawn party member (T444's uncertainty), so taking 652 / 653 would play
  nothing on him and Sora's 265 / 266 would never follow.
- Rescue needs Sora's state 657 from the 264 hold and his body inside Xemnas's group-7 shape. In xd3 the tour aid does
  not move a held Sora, and the hold carried him off the floor (y -1000), so the shape never touched him.

## Checks

- No code change; no build, lint or test for this record.
- Compared with the installed game running: NOT RUN.

## Uncertainty

- Whether the exe also restarts the 264 hold every tick: FUN_1403c65e0 calls the motion start (FUN_1403c8a40) with
  start frame 0 every time, so it seems to, but not run.
- What sends a list-deck row that targets Riku to Xemnas's TR11 (most likely the hook the script puts on Riku,
  `obj_hook` 1670) was not decompiled.
- Why Sora's stand-in falls through the floor during the hold was not traced.

## Verdict

BLOCKED for offered and taken: the commands, their source (mode-12 list deck, Rescue's shape) and their follow-ups are
traced, but the room has no mode-12 deck and no script-driven Riku.

## Next

A task of its own: build sheet mode 12 (rows above, Riku's `comd` art, FUN_1403db100 to end it), route its rows to
the hooking script's TR11, and let the final Xemnas script drive the party member Riku (attach, captures 259, motions
197 / 198); then check Rescue with Sora held on the floor.

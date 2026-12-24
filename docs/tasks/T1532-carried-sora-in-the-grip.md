# T1532: What carries Sora holds him in its grip and lets him go from there (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1532 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fights that show it), T1531 (the living door) |
| **Build/source identity** | local main at 86e22c3c plus this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | DONE 2026-12-22 |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/try7`, `runs/try8` step 241 (before), `runs/try11` (after), Dark Thorn's script in `scripts/B_BB110.txt`, the routines in `dec3` |

## Faults

Dark Thorn (step 241) grabs Sora, squeezes him, and throws him at the far wall, where its script
strikes him (ATKP 535). In the rewrite:

1. The grab never ended. Sora stayed on the boss from tick 5192 to the end of the run.
2. Let go, he fell short: his thrown motion stopped at its first pass, and its rise was not counted.
3. The grab could lock up a second way: struck and grabbed in the same tick, the script was told
   that he could still be harmed, took the blow for a new one and dropped its own next step.
4. He was carried at the boss's feet, not in its claw, and so was thrown along the floor. The strike
   at the wall wants him within 220 of a point 250 up, and never landed.

## What the original does

- An attachment made with flag bit 0 lasts while the holder's motion has range 13 (`FUN_1403b4980`,
  the head of every class's update, Sora's too).
- A motion with nothing queued goes on from its return frame, and the root's way adds up over the
  passes (`FUN_1403c6740`). All three axes of it move the body (`FUN_1403b7ca0`).
- `motion_capture_id` keeps its token when a captured clip ends; only another motion's start clears it
  (`FUN_1403c8a40`).
- A carried body's place is the holder's matrix (its own frame, or the posed bone) times where the
  body's own root is (`FUN_1403ccb90` on `FUN_1403b50f0`). Let go, it keeps that place and heading,
  reached from the holder's place as far as the walls allow (`FUN_1403da250`).

## Change

- `game/enemy`: `hold_or_let_go_of_player`, the range-13 test for Sora; the capture token kept past
  the clip's end; `World::player_carried`, the holder and bone of the tick.
- `game/player`: `Clip::looped_root`; a script's motion under a no-gravity range counts its rise and
  is solved off the floor; `carried`, one tick without his own move, gravity or walk-off.
- `test_room/enemy_script.rs`, `boss.rs`: the holder's frame, Sora placed at his root in it with its
  heading, and his way out of the hold; a captured motion that starts with range 27 is known to the
  script in the same tick.

[U] A bone of an object other than the script's own is not posed for this: its origin is used. The
body follows the holder's heading only, not the tilt of its bone. A motion's start moves the body by
where its root starts (`FUN_1403c73c0`); this is not added, no motion seen needs it.

## Checks

| Check | Result |
| --- | --- |
| The grab and the throw in Dark Thorn's script | PASS, read whole |
| Step 241 by play, before | grabbed at tick 5192, never let go |
| Step 241 by play, after | PASS: grabbed at 8364, thrown at 8398, 219 up at 8400, struck at the wall by ATKP 535 for 8 at 8448, on his feet at 8563; again in the second try (535 at 7215) |
| Step 240 by play (the living door, carried on code 0x4002) | PASS: won at the first try, tick 19907; ATKP 517 strikes at the end of every carry (7706, 12642, 15576) |
| Step 241 won | FAIL: the test player fell in all four tries, see T1527 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS, on an export of the commit alone |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand | NOT RUN |

Scripts of the other enemies the story's fights loaded that attach with flag bit 0: B_EX100, B_EX110,
F_MU070_BOSS, M_EX520, M_EX690, M_EX710 and M_EX900. Each is played as T1527 reaches it.

## Verdict

PASS at run level for the grab and the throw. Next: T1533, a failed mission that never ends.

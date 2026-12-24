# T1272: BB12's servants and lamp 3, re-checked under the T1246 move rule

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1272 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1215, T1245, T1246 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 84d9da24 |

## Question

T1245 found that neither BB12 servant could climb the two 130-unit steps
to lamp 3 under the ported jump and solver. T1246 then changed the ground
step: a move request now adds to the walk clip's root motion
(FUN_1403b89a0) instead of replacing it. The brief asked whether that
rule lets the servants climb without the T1215 lift aid
(`KH2RW_TOUR_UNSTICK`).

## Run

- Run t231a: step 231 of the current walk (BB12_GIMMICK), 4000 frames,
  on a private build with the T1271 aids. The walk's steps up to BB12
  were the same as at 84d9da24.
- It used the T1245 t204j aids (`KH2RW_TOUR_DEFEAT` for F_BB120, the
  shape commands, presses every 10 ticks) and no lift aid.

| Servant | Most-used acts | Highest y reached | Where it ended |
| --- | --- | --- | --- |
| actor 27 | `move_pass` 193 times, `move_hosei` 2 | 348 | x 1687, floor 300, z 540: the foot of the first step, as in T1245's t204j |
| actor 28 | `move_jump` 51, `move_path` 48, `idle_move_sora` 51 | 420 | back near the start, x -2684, z -1568 |

- Neither reached the 430 floor or lamp 3's floor at 560.
- The mission did not end in 4000 frames: GAUGEMIN at 2296, GAUGEMAX
  again at 3743, no end.

## Finding

The T1246 rule does not change T1245's result.
- Actor 27's hops still top out about 48 above the 300 floor.
- Actor 28 gets within 10 of the 430 floor, but not onto it.

The open question is still the one T1245 listed:
- the exe's air step may keep the move request for more than one tick;
- or the solver may climb while airborne;
- or the servants may never need these steps.

Only watching the installed game would settle it.

## Checks

| Check | Result |
| --- | --- |
| Test run without the lift aid (t231a) | FAIL: no servant reaches lamp 3 |
| Code change | none |
| Comparison with the installed game | NOT RUN |

## Verdict

BLOCKED, as in T1245: it needs an observation of the installed game or a
trace of the exe's jump mode with a move request. The T1215 lift aid stays
for test runs.

## Next

The Port Royal ship-stage flags and the Struggle replays' flags on the
walk.

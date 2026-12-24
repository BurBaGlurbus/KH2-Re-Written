# T1535: A motion a script starts is not cut to idle by the flinch before it (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1535 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it) |
| **Build/source identity** | local main at 08f97abc plus this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | DONE 2026-12-23 |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/hydra2` (before), `runs/hydra3` to `runs/hydra6` (after), listed by `acts.py`; the routines in `dec5`; the Hydra's motion triggers in `hydra-trig.txt`, its shapes in `hydra-col.txt` |

## Fault

The Hydra in Olympus Coliseum (step 291) is stunned when its HP reach the floor its script sets: act
`guillotine_chance` starts motion 191, waits 600 frames, then plays 192 and gives the HP back. The
reaction command of that moment (238) is on from frame 80 of motion 191 to its end.

In the rewrite the act started on the hit, over the flinch of that same hit. When motion 191 had run
once (159 ticks), the flinch's "idle comes next" was carried out: the Hydra stood in idle for the
rest of the 600 frames, with the command off.

## What the original does

A flinch and a landing start their motion with `FUN_1403c86a0` and put idle behind it with
`FUN_1403c8310`, in the motion queue (+0x50). `FUN_1403c86a0` and `FUN_1403c6dc0`, which are a
script's motion start and motion change, set the queue's two indices to 0 before anything else. When a
motion ends (`FUN_1403c6740`) with nothing queued, it goes on from its loop start. So a motion the
script starts over a flinch stays, and only the knock slide goes on.

## Change

- `source/game/enemy`: `Sysobj::drop_queued` empties the queue and, with it, what a flinch or a
  landing keeps for its end; the script's motion start and motion change, a synced follower's start
  and Mickey's attack use it. `Reaction::Slide` is what is left of the knock.

This is for every enemy whose act starts on the hit that sets it off, not the Hydra alone.

## Checks

| Check | Result |
| --- | --- |
| The routines above and the Hydra's act, read whole | PASS |
| Length of motion 191 in play, before | 159 ticks, then idle for 441 |
| The same, after | PASS: 600 ticks, then 192 |
| Command 238 offered and taken | NOT SEEN YET: it comes up behind the Hydra, and the test player has not got round there |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS, on an export of the commit with the test aid |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Verdict

PASS at run level for the length of the stun. The Hydra's fight was won later, with T1536 to T1543. Next: T1527's list.

# T1559: a reaction command that takes hold of Sora keeps him

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1559 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1532, T1558 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 35c79d96 |
| **State** | done |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/list9b` (step 506, before), `runs/list11` (after); the script listing in `lst`; routines in `dec5` |

## What was wrong

In step 506 Sora took the reaction command Rodeo and never got on the enemy (M_EX670). He stayed in
his riding motion where he stood, the enemy rode off without him on his stick, and neither ever came
out of it: 10000 ticks later both rides taken in the fight still went on, and nothing could end them.

## What the original does

- Rodeo's script plays its capture on Sora, hooks a routine on him, attaches him to the enemy with
  flag bit 0 and starts the enemy's act `rc_rodeo`, whose motion 241 holds range 13 throughout.
- The hooked routine lasts while Sora is attached. After 300 ticks, and once the enemy is off its
  jumps and its motion has played to its end, it starts `rc_rodeo_end`, plays the way down on Sora and
  lets him go. Where he is no longer attached it does none of this.
- FUN_1403b4980, at the head of an object's update, lets go of one attached with flag bit 0 when its
  holder's motion has no range 13.
- [I] The command he takes is carried out after that test. The act it starts then has its motion
  before the next one. Were it the other way round, Rodeo could never hold him.

T1532 made this test for Sora at the head of the holder's tick, after his commands. The enemy still
had its old motion there, so he was let go in the tick he was attached.

## Change

- `enemy_script.rs`: the test is left out in the tick after a command that attached him.

## Checks

| Check | Result |
| --- | --- |
| Rodeo in step 506 | PASS: both rides taken (ticks 1002 and 1548) carry him, offer their second command, Grand Cross, after three seconds, and end with it |
| Step 506 played again | PASS: won on the first try, in 3531 ticks (`runs/list11`) |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (`cargo clippy` for `enemy`, `player` and `main`: only older findings in other code) |
| Covering unit test | NOT RUN: neither kept test covers this |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- In the original a looping motion with another queued behind it goes on to that one at its end
  (`FUN_1403c6740`). The script's clock of a captured motion loops first. No fight was seen to need it.

## Verdict

PASS at run level for step 506. Play by hand NOT RUN. The ride's own end, `rc_rodeo_end`, was not seen:
both rides went on to Grand Cross.

## Next task

On through the list (T1527).

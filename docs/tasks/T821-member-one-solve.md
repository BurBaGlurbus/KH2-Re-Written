# T821 — The party members' ground movement as one solve a tick (#155)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T821 |
| **Gate** | G-PARTY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 9) |
| **Prerequisites** | T641, T670 (the ride and the members' edge refusal) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125d` |

Private evidence: none new (FUN_1403b9090 and FUN_1403b89a0 as in T217/T641). Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\pa-base`, `pa-new`, `ph-base`, `ph-new`.

## What the original does

A battle object moves once a tick. FUN_1403b9090 solves the mode's displacement, and FUN_1403b89a0 adds the motion's root delta to that displacement first, so both go through the map in one solve. The members are battle objects (T670).

## Changes

`player::party_members::Member` collects the tick's ground displacement and solves it once at the end of `tick`, after the motion controller (`solve_ground`):
- the walk or approach;
- a knock-slide without a reaction motion;
- an attack's root motion, from the step or from the controller's clock.

Before, each of these ran its own solve, so a slide and a walk, or a walk and a root delta, in the same tick meant two solves. The modes with their own solve keep it: the reaction step, the hop, an air attack's jump, the fall after a special, and the flying specials.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo build --release -p main` | PASS |
| Party-anim tour (`test-room-arena-07.json`, `--party-anim-tour`), main's build against this one | PASS: 337 `party_anim` samples with identical positions and motions |
| Party-hit tour, both builds | PASS: 183 `party_hit` and 271 hit/motion-sound events, identical in order, tick and value; member sound positions identical |
| A member moving across a map edge or onto a moving mesh in a run | NOT RUN (the arena is flat) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] A walk and a slide in the same tick could only differ from before at a wall or edge; the flat arena tours show no change, which is all they can show.
- The leash pull in `party_room.rs`, the room's own catch-up move, is still a separate move.

## Verdict

PASS: the members move with one solve a tick. An enemy on a moving mesh stays open in #155.

## Next

#155: an enemy on a moving mesh in a run.

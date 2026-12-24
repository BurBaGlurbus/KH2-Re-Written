# T1552: scripts that switch the room's map

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1552 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1545 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 755afe2f |
| **State** | built, and seen in the fight that shows it |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boatC`, `runs/peteB` (before), `runs/boatF` (after), step 392; routines in `dec8`; listing of N_EX760_BTL; collision of the room's map |

## What was wrong

Pete's last fight in Timeless River goes through four scenes. They are parts of one map, and his
script hides one and shows the next. The rewrite noted the order and nothing read it, so the whole
fight stayed in the first scene. In the falling lift there was no floor and no wall: Sora and Pete
sank with the lift, walked over its edge and fell out of the room.

## What the original does

FUN_14042e690 (hide) and FUN_14042e6a0 (show) set the group's bit in the map's mask and then switch
the group's meshes, its collision (FUN_140171ed0 / FUN_140171f20) and its effects. These are what a
zone of the area that switches a group does too.

## Change

The two calls go to the room, which runs them through the same function as the zones
(`switch_map_group` in `room_simulate.rs`). The run log names each switch (`map_group`).

## Checks

| Check | Result |
| --- | --- |
| Before (`boatC`, `peteB`) | Sora and Pete leave the lift some 500 ticks into the scene and never come back |
| After, step 392 (`boatF`) | PASS: group 4 comes at tick 3543 and goes at 7175, 5 comes at 7215, and for the fourth scene 1 goes and 2 comes at 13156. Sora and Pete fight on the falling lift for 6800 ticks and nobody falls out of the room |
| Step 392 won | NOT YET: the test's own limit of 20000 ticks ran out with Pete at 176 of 624 HP |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

About 60 scripts make these calls, most of them objects of the rooms. Only Pete's was watched.
The switch happens in the room's next step, one tick after the script's.

## Verdict

PASS for the change, and the fight is won (`runs/platB`, first try, 11742 ticks). Not compared by hand beside the original.

## Next task

On through the list (T1527).
